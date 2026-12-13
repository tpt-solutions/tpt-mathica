//! Subprocess-based first-order ATP integration (spec §7.5, Phase 3 item 2).
//!
//! A kernel conjecture is translated to a TPTP FOF problem and handed to an
//! external automatic theorem prover (Vampire by default, E as an alternative).
//! The prover's SZS verdict is parsed into an [`AtpOutcome`].
//!
//! **Trust boundary (spec §6).** The ATP is an *oracle*: its verdict is never
//! trusted as a certified proof. A `Proved` result merely means the external
//! tool claims the statement is valid; the trusted Rust kernel must still check
//! any proof that is ultimately accepted. Matching the existing `lean_interop`
//! oracle, external verdicts are always treated as unverified until re-checked.

use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use tpt_mathica_kernel::term::{Prim, RcTerm, Term};

/// Configuration for the ATP subprocess.
#[derive(Debug, Clone)]
pub struct AtpConfig {
    /// Executable name or path (`vampire`, `eprover`, ...).
    pub binary: String,
    /// Wall-clock timeout in seconds; the child is killed afterwards.
    pub timeout_secs: u64,
    /// Extra arguments passed verbatim to the prover.
    pub extra_args: Vec<String>,
}

impl AtpConfig {
    /// E prover built from source inside the WSL Ubuntu-24.04 distribution,
    /// reading TPTP from stdin. E is first-order only: it cannot read `$int`
    /// or `$o` sorts, so the nat-arithmetic translation needs a prover such
    /// as Vampire in TFF mode.
    pub fn eprover_wsl() -> Self {
        AtpConfig {
            binary: "wsl".to_string(),
            timeout_secs: 30,
            extra_args: vec![
                "-d".to_string(),
                "Ubuntu-24.04".to_string(),
                "--".to_string(),
                "/opt/eprover/install/bin/eprover".to_string(),
                "--tptp3-format".to_string(),
                "-s".to_string(),
                "--cpu-limit=20".to_string(),
            ],
        }
    }
}

impl Default for AtpConfig {
    fn default() -> Self {
        AtpConfig {
            binary: "vampire".to_string(),
            timeout_secs: 15,
            extra_args: Vec::new(),
        }
    }
}

/// Verdict returned by the ATP oracle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtpOutcome {
    /// The prover reported the conjecture as valid (SZS `Theorem`/`Unsatisfiable`).
    Proved,
    /// The prover found a model falsifying the conjecture (SZS `Satisfiable`/
    /// `CounterSatisfiable`).
    Disproved,
    /// The prover gave no conclusive answer (gave up, timeout, resource out, or
    /// an unsupported problem shape).
    Unknown,
    /// The prover binary could not be launched on this machine.
    Unavailable,
}

// ---------------------------------------------------------------------------
// TPTP FOF translation
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Translator {
    /// Bound variable names, outermost first. `Var(i)` maps to
    /// `env[env.len() - 1 - i]` (de Bruijn index 0 = innermost).
    env: Vec<String>,
    counter: usize,
}

impl Translator {
    fn fresh(&mut self) -> String {
        let n = self.counter;
        self.counter += 1;
        format!("X{n}")
    }

    fn var_name(&self, i: u32) -> Option<&str> {
        let len = self.env.len();
        let idx = len.checked_sub(1)?.checked_sub(i as usize)?;
        self.env.get(idx).map(|s| s.as_str())
    }

    /// Translate a closed proposition (the conjecture) to a TPTP FOF formula.
    fn formula(&mut self, t: &RcTerm) -> Option<String> {
        match t.as_ref() {
            Term::Const(Prim::BTrue) => Some("$true".to_string()),
            Term::Const(Prim::BFalse) => Some("$false".to_string()),
            Term::Var(i) => self.var_name(*i).map(|s| s.to_string()),
            Term::App { f, a } => self.app_formula(f, a),
            Term::Eq { lhs, rhs, .. } => {
                let l = self.value(lhs)?;
                let r = self.value(rhs)?;
                Some(format!("({l} = {r})"))
            }
            Term::Pi { dom, body } => self.pi(dom, body),
            _ => None,
        }
    }

    fn app_formula(&mut self, f: &RcTerm, a: &RcTerm) -> Option<String> {
        if let Term::App { f: f2, a: a2 } = f.as_ref() {
            if let Term::Const(p) = f2.as_ref() {
                return match p {
                    Prim::Gt => Some(self.bin("$greater", a2, a)?),
                    Prim::Ge => Some(self.bin("$greatereq", a2, a)?),
                    Prim::Lt => Some(self.bin("$less", a2, a)?),
                    Prim::Le => Some(self.bin("$lesseq", a2, a)?),
                    Prim::EqNat => Some(self.bin("=", a2, a)?),
                    Prim::And => {
                        let l = self.formula(a2)?;
                        let r = self.formula(a)?;
                        Some(format!("({l} & {r})"))
                    }
                    Prim::Or => {
                        let l = self.formula(a2)?;
                        let r = self.formula(a)?;
                        Some(format!("({l} | {r})"))
                    }
                    _ => None,
                };
            }
        }
        if let Term::Const(Prim::Not) = f.as_ref() {
            let inner = self.formula(a)?;
            return Some(format!("(~ {inner})"));
        }
        None
    }

    fn bin(&mut self, op: &str, l: &RcTerm, r: &RcTerm) -> Option<String> {
        let l = self.value(l)?;
        let r = self.value(r)?;
        // `=` is the built-in infix relation; the rest are TPTP system
        // predicates/functions applied in prefix form (`$greater(X0, 0)`).
        if op == "=" {
            Some(format!("({l} = {r})"))
        } else {
            Some(format!("{op}({l}, {r})"))
        }
    }

    fn pi(&mut self, dom: &RcTerm, body: &RcTerm) -> Option<String> {
        match dom.as_ref() {
            Term::Nat | Term::Const(Prim::BoolTy) => {
                let name = self.fresh();
                let sort = if matches!(dom.as_ref(), Term::Nat) {
                    "$int"
                } else {
                    "$o"
                };
                self.env.push(name.clone());
                let b = self.formula(body)?;
                self.env.pop();
                // A nat is an integer restricted to be non-negative.
                if matches!(dom.as_ref(), Term::Nat) {
                    Some(format!("! [{name} : {sort}] : (({name} >= 0) => {b})"))
                } else {
                    Some(format!("! [{name} : {sort}] : {b}"))
                }
            }
            // Proposition domain: non-dependent implication `dom => body`.
            _ => {
                let d = self.formula(dom)?;
                let name = self.fresh();
                self.env.push(name);
                let b = self.formula(body)?;
                self.env.pop();
                Some(format!("({d} => {b})"))
            }
        }
    }

    /// Translate a value/term expression (arithmetic, numerals, variables).
    fn value(&mut self, t: &RcTerm) -> Option<String> {
        if let Some(n) = Term::as_nat(t) {
            return Some(n.to_string());
        }
        match t.as_ref() {
            Term::Var(i) => self.var_name(*i).map(|s| s.to_string()),
            Term::App { f, a } => {
                if let Term::App { f: f2, a: a2 } = f.as_ref() {
                    if let Term::Const(p) = f2.as_ref() {
                        let l = self.value(a2)?;
                        let r = self.value(a)?;
                        let op = match p {
                            Prim::Add => "$sum",
                            Prim::Mul => "$product",
                            // `$difference` does not truncate at zero, so nat
                            // subtraction is outside this translation.
                            Prim::Sub => return None,
                            _ => return None,
                        };
                        return Some(format!("{op}({l}, {r})"));
                    }
                }
                None
            }
            _ => None,
        }
    }
}

/// Translate a kernel conjecture into a TPTP FOF formula, or `None` if the
/// term uses constructs outside the supported arithmetic/Boolean fragment.
pub fn to_tptp(term: &RcTerm) -> Option<String> {
    let mut tr = Translator::default();
    tr.formula(term)
}

// ---------------------------------------------------------------------------
// Prover invocation and SZS parsing
// ---------------------------------------------------------------------------

/// Ask the configured ATP to prove `term`.
///
/// Returns [`AtpOutcome::Unavailable`] when the binary cannot be launched, and
/// [`AtpOutcome::Unknown`] for unsupported problem shapes or inconclusive runs.
pub fn prove_atp(term: &RcTerm, cfg: &AtpConfig) -> AtpOutcome {
    let formula = match to_tptp(term) {
        Some(f) => f,
        None => return AtpOutcome::Unknown,
    };
    let problem = format!("fof(tpt_goal, conjecture, ({formula})).\n");
    run_prover(&problem, cfg)
}

fn run_prover(problem: &str, cfg: &AtpConfig) -> AtpOutcome {
    let mut cmd = Command::new(&cfg.binary);
    cmd.args(&cfg.extra_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child: Child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return AtpOutcome::Unavailable,
    };

    if let Some(mut stdin) = child.stdin.take() {
        if stdin.write_all(problem.as_bytes()).is_err() {
            let _ = child.kill();
            return AtpOutcome::Unknown;
        }
    }

    let deadline = Instant::now() + Duration::from_secs(cfg.timeout_secs);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    return AtpOutcome::Unknown;
                }
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => {
                let _ = child.kill();
                return AtpOutcome::Unknown;
            }
        }
    };

    let output = match child.wait_with_output() {
        Ok(o) => o,
        Err(_) => return AtpOutcome::Unknown,
    };
    if !status.success() && output.stdout.is_empty() && output.stderr.is_empty() {
        return AtpOutcome::Unavailable;
    }

    let combined = String::from_utf8_lossy(&output.stdout)
        .lines()
        .chain(String::from_utf8_lossy(&output.stderr).lines())
        .collect::<Vec<_>>()
        .join("\n");
    parse_szs(&combined)
}

/// Parse an SZS status line from prover output.
fn parse_szs(text: &str) -> AtpOutcome {
    for line in text.lines() {
        if let Some(pos) = line.find("SZS status") {
            let rest = &line[pos + "SZS status".len()..];
            let token = rest.split_whitespace().next().unwrap_or("");
            return match token {
                "Theorem" | "Unsatisfiable" => AtpOutcome::Proved,
                "CounterSatisfiable" | "Satisfiable" => AtpOutcome::Disproved,
                "Timeout" | "ResourceOut" | "GaveUp" | "User" => AtpOutcome::Unknown,
                _ => AtpOutcome::Unknown,
            };
        }
    }
    AtpOutcome::Unknown
}

// ---------------------------------------------------------------------------
// TSTP proof import
// ---------------------------------------------------------------------------

/// One statement of a TSTP derivation: `fof(name, role, formula, source).`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TstpStep {
    /// Language keyword: `fof`, `cnf`, `tff`, or `thf`.
    pub language: String,
    pub name: String,
    pub role: String,
    /// The formula text exactly as the prover printed it, without the
    /// outer parentheses of the statement.
    pub formula: String,
    /// The source/info annotation, if the prover printed one.
    pub source: Option<String>,
}

/// Parse every TSTP statement in `text`. Statements may span lines. Text that
/// is not a statement (SZS comments, blank lines, prover banners) is skipped.
///
/// The parser only reads the derivation's shape: it does not check that the
/// steps are valid. Acceptance is still the kernel's job.
pub fn parse_tstp(text: &str) -> Vec<TstpStep> {
    let mut steps = Vec::new();
    let mut rest = text;
    while let Some(start) = find_statement_start(rest) {
        let slice = &rest[start..];
        let Some(end) = statement_end(slice) else { break };
        if let Some(step) = parse_statement(&slice[..end]) {
            steps.push(step);
        }
        rest = &slice[end..];
    }
    steps
}

/// Byte offset of the next line-initial `fof(`, `cnf(`, `tff(`, or `thf(`.
fn find_statement_start(text: &str) -> Option<usize> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        if ["fof(", "cnf(", "tff(", "thf("].iter().any(|k| t.starts_with(k)) {
            return Some(offset + (line.len() - t.len()));
        }
        offset += line.len();
    }
    None
}

/// Byte offset just past the `).` that closes the statement starting at 0.
/// Parentheses inside quoted strings are ignored.
fn statement_end(s: &str) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_quote = false;
    let mut prev_escape = false;
    let bytes = s.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if in_quote {
            if prev_escape {
                prev_escape = false;
            } else if b == b'\\' {
                prev_escape = true;
            } else if b == b'\'' {
                in_quote = false;
            }
            continue;
        }
        match b {
            b'\'' => in_quote = true,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    // Expect the terminating `.`, possibly after spaces.
                    let tail = &s[i + 1..];
                    let dot = tail.find('.')?;
                    return Some(i + 1 + dot + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Split `fof(name, role, formula, source).` into its parts.
fn parse_statement(stmt: &str) -> Option<TstpStep> {
    let open = stmt.find('(')?;
    let language = stmt[..open].trim().to_string();
    let inner_end = stmt.rfind(')')?;
    let inner = &stmt[open + 1..inner_end];
    // Top-level comma split (respecting parentheses and quotes).
    let parts = split_top_level(inner);
    if parts.len() < 3 {
        return None;
    }
    Some(TstpStep {
        language,
        name: parts[0].trim().to_string(),
        role: parts[1].trim().to_string(),
        formula: parts[2].trim().to_string(),
        source: parts.get(3).map(|s| s.trim().to_string()),
    })
}

fn split_top_level(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut in_quote = false;
    let mut prev_escape = false;
    let mut cur = String::new();
    for ch in s.chars() {
        if in_quote {
            cur.push(ch);
            if prev_escape {
                prev_escape = false;
            } else if ch == '\\' {
                prev_escape = true;
            } else if ch == '\'' {
                in_quote = false;
            }
            continue;
        }
        match ch {
            '\'' => {
                in_quote = true;
                cur.push(ch);
            }
            '(' | '[' => {
                depth += 1;
                cur.push(ch);
            }
            ')' | ']' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(ch),
        }
    }
    parts.push(cur);
    parts
}

/// The steps between `% SZS output start ...` and `% SZS output end ...`, if
/// the prover printed a proof. Returns all steps when no markers are present.
pub fn proof_steps(text: &str) -> Vec<TstpStep> {
    let body = match (text.find("SZS output start"), text.find("SZS output end")) {
        (Some(a), Some(b)) if a < b => &text[a..b],
        _ => text,
    };
    parse_tstp(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_mathica_elaborator::elaborate;
    use tpt_mathica_parser::parse_expr;

    const E_STYLE_PROOF: &str = "\
# SZS status Theorem
# SZS output start CNFRefutation
fof(a, axiom, ![X]: p(X), file('problem.p', a)).
fof(g, negated_conjecture, ~p(c), file('problem.p', g)).
cnf(c_0_2, plain, (p(X))).
cnf(c_0_3, plain, (~p(c)), inference(rw, [status(thm)], [g])).
# SZS output end CNFRefutation
";

    #[test]
    fn szs_status_is_read_from_proof_output() {
        assert_eq!(parse_szs(E_STYLE_PROOF), AtpOutcome::Proved);
    }

    #[test]
    fn tstp_steps_are_extracted_in_order() {
        let steps = proof_steps(E_STYLE_PROOF);
        assert_eq!(steps.len(), 4);
        assert_eq!(steps[0].language, "fof");
        assert_eq!(steps[0].name, "a");
        assert_eq!(steps[0].role, "axiom");
        assert_eq!(steps[0].formula, "![X]: p(X)");
        assert_eq!(steps[0].source.as_deref(), Some("file('problem.p', a)"));
        assert_eq!(steps[2].language, "cnf");
        assert_eq!(steps[2].formula, "(p(X))");
        assert_eq!(steps[3].source.as_deref(), Some("inference(rw, [status(thm)], [g])"));
    }

    #[test]
    fn multi_line_statement_and_quoted_parentheses_are_handled() {
        let text = "fof(long, axiom,\n  ![X]: (p(X) => q(X)),\n  file('a (b).p', long)).\n";
        let steps = parse_tstp(text);
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].formula, "![X]: (p(X) => q(X))");
        assert_eq!(steps[0].source.as_deref(), Some("file('a (b).p', long)"));
    }

    #[test]
    fn non_statement_text_is_ignored() {
        assert!(parse_tstp("% a comment\nSZS status Satisfiable\n").is_empty());
    }

    #[test]
    fn truncated_statement_is_not_returned() {
        assert!(parse_tstp("fof(a, axiom, p(c)").is_empty());
    }

    fn tptp_of(src: &str) -> Option<String> {
        let e = parse_expr(src).unwrap();
        let term = elaborate(&e).unwrap();
        to_tptp(&term)
    }

    #[test]
    fn translates_forall_quantifier() {
        let f = tptp_of("forall n : nat, n >= 0").unwrap();
        assert!(f.contains("! [X0 : $int] :"), "got: {f}");
        assert!(f.contains("$greatereq(X0, 0)"), "got: {f}");
    }

    #[test]
    fn translates_implication() {
        let f = tptp_of("forall n : nat, n > 0 -> n * n > n").unwrap();
        assert!(f.contains("! [X0 : $int] :"), "got: {f}");
        assert!(f.contains("$greater(X0, 0) =>"), "got: {f}");
        assert!(f.contains("$product(X0, X0)"), "got: {f}");
    }

    #[test]
    fn translates_boolean_connectives() {
        let f = tptp_of("forall b : bool, b or (not b)").unwrap();
        assert!(f.contains("! [X0 : $o] :"), "got: {f}");
        assert!(f.contains("|"), "got: {f}");
        assert!(f.contains("~"), "got: {f}");
    }

    #[test]
    fn unsupported_shape_returns_none() {
        // An arithmetic expression used where a proposition is expected cannot be
        // translated to a TPTP formula.
        let e = parse_expr("forall n : nat, n + 1").unwrap();
        let term = elaborate(&e).unwrap();
        assert!(to_tptp(&term).is_none());
    }

    #[test]
    fn nat_quantifier_is_guarded_non_negative() {
        let f = tptp_of("forall n : nat, n >= 0").unwrap();
        assert!(f.contains("(X0 >= 0) =>") || f.contains(" >= 0) =>"), "got: {f}");
    }

    #[test]
    fn nat_subtraction_is_not_translated() {
        // `$difference` would not truncate at zero, so it must be refused.
        assert!(tptp_of("forall n : nat, forall m : nat, n - m >= 0").is_none());
    }

    #[test]
    fn eprover_in_wsl_decides_untyped_fof() {
        // Skip when WSL or the E build is not present on this machine.
        let cfg = AtpConfig::eprover_wsl();
        let valid = "fof(a, axiom, ![X]: p(X)).\nfof(g, conjecture, p(c)).\n";
        let invalid = "fof(a, axiom, p(c)).\nfof(g, conjecture, q(c)).\n";
        match run_prover(valid, &cfg) {
            AtpOutcome::Unavailable => return,
            v => assert_eq!(v, AtpOutcome::Proved),
        }
        assert_eq!(run_prover(invalid, &cfg), AtpOutcome::Disproved);
    }

    #[test]
    fn unavailable_when_binary_missing() {
        let cfg = AtpConfig {
            binary: "this-binary-should-not-exist-xyz".to_string(),
            timeout_secs: 2,
            extra_args: vec![],
        };
        let term = elaborate(&parse_expr("forall n : nat, n >= 0").unwrap()).unwrap();
        assert_eq!(prove_atp(&term, &cfg), AtpOutcome::Unavailable);
    }
}
