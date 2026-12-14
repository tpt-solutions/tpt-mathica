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

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::proof_check::{check_refutation, ProofCheck};
use tpt_mathica_kernel::term::{Prim, RcTerm, Term};

/// How a conjecture is written for the prover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encoding {
    /// Typed TFF: nats are `$int` with a `>= 0` guard, and arithmetic is
    /// interpreted (`$sum`, `$greater`, ...). Needs a TFF-capable prover such
    /// as Vampire. A `Disproved` verdict is a real counterexample over `$int`
    /// restricted to non-negative values.
    #[default]
    Typed,
    /// Untyped FOF for first-order provers such as E. Nat is an uninterpreted
    /// sort guarded by `nat/1`, arithmetic is uninterpreted, numerals are
    /// `s`-chains over `zero`, and the nat axioms in [`NAT_AXIOMS_UNTYPED`] are
    /// added as hypotheses. Each axiom is true in ℕ, so a `Proved` verdict is a
    /// proof about ℕ. A `Disproved` verdict is *not* a counterexample in ℕ, so
    /// it is reported as `Unknown`.
    UntypedFof,
}

/// Configuration for the ATP subprocess.
/// Locate a prover binary: the environment variable `var` if set, otherwise the
/// first of `names` found on `PATH`.
fn find_native(var: &str, names: &[&str]) -> Option<String> {
    if let Some(p) = std::env::var_os(var).filter(|p| !p.is_empty()) {
        return Some(p.to_string_lossy().into_owned());
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
    }
    None
}

impl AtpConfig {
    /// E from `TPT_EPROVER` or `PATH` when present, otherwise the WSL build.
    /// The native path is not run on this machine's test setup, so only the WSL
    /// route is covered by tests.
    pub fn eprover_default() -> Self {
        match find_native("TPT_EPROVER", &["eprover", "eprover.exe"]) {
            Some(bin) => AtpConfig {
                binary: bin,
                timeout_secs: 30,
                extra_args: vec![
                    "--tptp3-format".to_string(),
                    "-s".to_string(),
                    "--cpu-limit=20".to_string(),
                ],
                encoding: Encoding::UntypedFof,
            },
            None => Self::eprover_wsl(),
        }
    }

    /// Vampire from `TPT_VAMPIRE` or `PATH` when present, otherwise the WSL build.
    /// Native runs read the problem from stdin (no file argument).
    pub fn vampire_default() -> Self {
        match find_native("TPT_VAMPIRE", &["vampire", "vampire.exe"]) {
            Some(bin) => AtpConfig {
                binary: bin,
                timeout_secs: 30,
                extra_args: vec![
                    "--input_syntax".to_string(),
                    "tptp".to_string(),
                    "--proof".to_string(),
                    "tptp".to_string(),
                    "-t".to_string(),
                    "20".to_string(),
                ],
                encoding: Encoding::Typed,
            },
            None => Self::vampire_wsl(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AtpConfig {
    /// Executable name or path (`vampire`, `eprover`, ...).
    pub binary: String,
    /// Wall-clock timeout in seconds; the child is killed afterwards.
    pub timeout_secs: u64,
    /// Extra arguments passed verbatim to the prover.
    pub extra_args: Vec<String>,
    /// Problem encoding the prover accepts.
    pub encoding: Encoding,
}

impl AtpConfig {
    /// E prover built from source inside the WSL Ubuntu-24.04 distribution,
    /// reading TPTP from stdin. E is first-order only, so this uses the
    /// untyped encoding. Its verdicts cover only the nat fragment that the
    /// axioms reach, so arithmetic obligations beyond them stay `Unknown`.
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
            encoding: Encoding::UntypedFof,
        }
    }
}

impl AtpConfig {
    /// Vampire 5.1.2 built from source inside WSL Ubuntu-24.04 at
    /// `/opt/vampire/bin/vampire`. It reads TPTP from stdin, prints a TSTP
    /// proof for the checker, and uses the typed TFF encoding (its `$int`
    /// support is the reason for Vampire over E on arithmetic).
    pub fn vampire_wsl() -> Self {
        AtpConfig {
            binary: "wsl".to_string(),
            timeout_secs: 30,
            extra_args: vec![
                "-d".to_string(),
                "Ubuntu-24.04".to_string(),
                "--".to_string(),
                "/opt/vampire/bin/vampire".to_string(),
                "--input_syntax".to_string(),
                "tptp".to_string(),
                "--proof".to_string(),
                "tptp".to_string(),
                "-t".to_string(),
                "20".to_string(),
                "/dev/stdin".to_string(),
            ],
            encoding: Encoding::Typed,
        }
    }
}

impl Default for AtpConfig {
    fn default() -> Self {
        AtpConfig {
            binary: "vampire".to_string(),
            timeout_secs: 15,
            extra_args: Vec::new(),
            encoding: Encoding::Typed,
        }
    }
}

/// Background facts about ℕ for the untyped encoding, with `nat/1` as the
/// sort predicate and `zero`/`s`/`add`/`mul`/`lt`/`le`/`gt`/`ge` as the
/// arithmetic symbols. Each is true in ℕ under the standard interpretation.
/// Adding a false one would make `Proved` verdicts unsound, so keep this list
/// to standard facts only.
pub const NAT_AXIOMS_UNTYPED: &[&str] = &[
    "nat(zero)",
    "![X] : (nat(X) => nat(s(X)))",
    "![X, Y] : ((nat(X) & nat(Y)) => nat(add(X, Y)))",
    "![X, Y] : ((nat(X) & nat(Y)) => nat(mul(X, Y)))",
    "![X] : (nat(X) => ~(s(X) = zero))",
    "![X, Y] : ((nat(X) & nat(Y) & s(X) = s(Y)) => X = Y)",
    "![X] : (nat(X) => add(X, zero) = X)",
    "![X, Y] : ((nat(X) & nat(Y)) => add(X, s(Y)) = s(add(X, Y)))",
    "![X] : (nat(X) => mul(X, zero) = zero)",
    "![X, Y] : ((nat(X) & nat(Y)) => mul(X, s(Y)) = add(mul(X, Y), X))",
    "![X] : (nat(X) => ~lt(X, X))",
    "![X] : (nat(X) => lt(X, s(X)))",
    "![X, Y, Z] : ((nat(X) & nat(Y) & nat(Z) & lt(X, Y) & lt(Y, Z)) => lt(X, Z))",
    "![X, Y] : ((nat(X) & nat(Y)) => (lt(X, Y) | X = Y | lt(Y, X)))",
    "![X, Y] : ((nat(X) & nat(Y)) => (ge(X, Y) <=> ~lt(X, Y)))",
    "![X, Y] : ((nat(X) & nat(Y)) => (gt(X, Y) <=> lt(Y, X)))",
    "![X, Y] : ((nat(X) & nat(Y)) => (le(X, Y) <=> ge(Y, X)))",
    "![X] : (nat(X) => ge(X, zero))",
];

/// Largest numeral written as an `s`-chain in the untyped encoding.
const MAX_UNTYPED_NUMERAL: u64 = 64;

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
    /// Emit the untyped FOF encoding instead of TFF.
    untyped: bool,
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
        // `=` is the built-in infix relation; the rest are prefix predicates.
        // TFF uses the `$` system symbols; the untyped encoding uses plain
        // uninterpreted names that the nat axioms constrain.
        if op == "=" {
            return Some(format!("({l} = {r})"));
        }
        let op = if self.untyped {
            match op {
                "$greater" => "gt",
                "$greatereq" => "ge",
                "$less" => "lt",
                "$lesseq" => "le",
                other => other,
            }
        } else {
            op
        };
        Some(format!("{op}({l}, {r})"))
    }

    fn pi(&mut self, dom: &RcTerm, body: &RcTerm) -> Option<String> {
        match dom.as_ref() {
            // Quantifying over propositions needs a sort FOF does not have.
            Term::Const(Prim::BoolTy) if self.untyped => None,
            Term::Nat => {
                let name = self.fresh();
                self.env.push(name.clone());
                let b = self.formula(body)?;
                self.env.pop();
                if self.untyped {
                    Some(format!("! [{name}] : (nat({name}) => {b})"))
                } else {
                    // A nat is an integer restricted to be non-negative. The
                    // guard uses the TPTP system predicate, since `>=` is not
                    // TPTP syntax.
                    Some(format!("! [{name} : $int] : ($greatereq({name}, 0) => {b})"))
                }
            }
            Term::Const(Prim::BoolTy) => {
                let name = self.fresh();
                self.env.push(name.clone());
                let b = self.formula(body)?;
                self.env.pop();
                Some(format!("! [{name} : $o] : {b}"))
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
            return if self.untyped {
                numeral_untyped(n)
            } else {
                Some(n.to_string())
            };
        }
        match t.as_ref() {
            Term::Var(i) => self.var_name(*i).map(|s| s.to_string()),
            Term::App { f, a } => {
                if let Term::App { f: f2, a: a2 } = f.as_ref() {
                    if let Term::Const(p) = f2.as_ref() {
                        let l = self.value(a2)?;
                        let r = self.value(a)?;
                        let op = match (p, self.untyped) {
                            (Prim::Add, false) => "$sum",
                            (Prim::Mul, false) => "$product",
                            (Prim::Add, true) => "add",
                            (Prim::Mul, true) => "mul",
                            // `$difference` does not truncate at zero, so nat
                            // subtraction is outside this translation.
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

/// A numeral as an `s`-chain over `zero`, for the untyped encoding.
fn numeral_untyped(n: u64) -> Option<String> {
    if n > MAX_UNTYPED_NUMERAL {
        return None;
    }
    let mut s = "zero".to_string();
    for _ in 0..n {
        s = format!("s({s})");
    }
    Some(s)
}

/// Translate a kernel conjecture into a TFF-style TPTP formula, or `None` if
/// the term uses constructs outside the supported arithmetic/Boolean fragment.
pub fn to_tptp(term: &RcTerm) -> Option<String> {
    to_tptp_with(term, Encoding::Typed)
}

/// Translate a kernel conjecture for the given encoding.
pub fn to_tptp_with(term: &RcTerm, enc: Encoding) -> Option<String> {
    let mut tr = Translator {
        untyped: enc == Encoding::UntypedFof,
        ..Translator::default()
    };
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
    prove_atp_checked(term, cfg).outcome
}

/// An ATP verdict together with the re-check of the proof it printed.
#[derive(Debug, Clone)]
pub struct CheckedAtp {
    pub outcome: AtpOutcome,
    /// Result of re-checking the TSTP refutation. `None` when the prover
    /// printed no proof, or the verdict was not `Proved`.
    pub proof: Option<ProofCheck>,
}

impl CheckedAtp {
    /// The prover claimed `Proved`, and the checker re-verified the refutation
    /// from its clauses. This is the strongest claim the external path makes:
    /// the clausification leaves are still trusted (see [`crate::proof_check`]).
    pub fn is_certified(&self) -> bool {
        self.outcome == AtpOutcome::Proved && self.proof.as_ref().is_some_and(|p| p.refuted)
    }
}

/// Ask the configured ATP to prove `term`, and re-check any proof it prints.
pub fn prove_atp_checked(term: &RcTerm, cfg: &AtpConfig) -> CheckedAtp {
    let unknown = CheckedAtp { outcome: AtpOutcome::Unknown, proof: None };
    let Some(formula) = to_tptp_with(term, cfg.encoding) else {
        return unknown;
    };
    let mut problem = String::new();
    if cfg.encoding == Encoding::UntypedFof {
        for (i, ax) in NAT_AXIOMS_UNTYPED.iter().enumerate() {
            problem.push_str(&format!("fof(nat_ax_{i}, axiom, {ax}).\n"));
        }
    }
    // The typed encoding uses `$int`/`$o` sorts, which only TFF input accepts.
    let lang = match cfg.encoding {
        Encoding::Typed => "tff",
        Encoding::UntypedFof => "fof",
    };
    problem.push_str(&format!("{lang}(tpt_goal, conjecture, ({formula})).\n"));

    let (raw, text) = run_prover_full(&problem, cfg);
    let outcome = match raw {
        // In the untyped encoding a countermodel need not be a model of ℕ, so
        // it does not refute the conjecture over nat.
        AtpOutcome::Disproved if cfg.encoding == Encoding::UntypedFof => AtpOutcome::Unknown,
        v => v,
    };
    let proof = if outcome == AtpOutcome::Proved {
        let steps = proof_steps(&text);
        (!steps.is_empty()).then(|| check_refutation(&steps))
    } else {
        None
    };
    CheckedAtp { outcome, proof }
}

/// Run the prover on `problem`. Returns the verdict and the raw output, which
/// holds the proof for the checker.
fn run_prover_full(problem: &str, cfg: &AtpConfig) -> (AtpOutcome, String) {
    let mut cmd = Command::new(&cfg.binary);
    cmd.args(&cfg.extra_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child: Child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return (AtpOutcome::Unavailable, String::new()),
    };

    // Drain both pipes while the prover runs. Otherwise a proof larger than
    // the pipe buffer blocks the prover, which then looks like a timeout.
    let out_reader = child.stdout.take().map(read_in_thread);
    let err_reader = child.stderr.take().map(read_in_thread);

    if let Some(mut stdin) = child.stdin.take() {
        // A prover that exits early closes stdin; its output decides the verdict.
        let _ = stdin.write_all(problem.as_bytes());
    }

    let deadline = Instant::now() + Duration::from_secs(cfg.timeout_secs);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if Instant::now() >= deadline {
                    // The readers are not joined here: a wrapper such as `wsl`
                    // can leave the prover holding the pipes after the kill.
                    let _ = child.kill();
                    return (AtpOutcome::Unknown, String::new());
                }
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => {
                let _ = child.kill();
                return (AtpOutcome::Unknown, String::new());
            }
        }
    };

    let stdout = join_reader(out_reader);
    let stderr = join_reader(err_reader);
    if !status.success() && stdout.is_empty() && stderr.is_empty() {
        return (AtpOutcome::Unavailable, String::new());
    }

    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&stdout),
        String::from_utf8_lossy(&stderr)
    );
    (parse_szs(&text), text)
}

fn read_in_thread<R: Read + Send + 'static>(mut r: R) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = r.read_to_end(&mut buf);
        buf
    })
}

fn join_reader(h: Option<thread::JoinHandle<Vec<u8>>>) -> Vec<u8> {
    h.and_then(|h| h.join().ok()).unwrap_or_default()
}

/// Verdict only, for callers that do not need the proof.
#[cfg(test)]
fn run_prover(problem: &str, cfg: &AtpConfig) -> AtpOutcome {
    run_prover_full(problem, cfg).0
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
        assert!(f.contains("$greatereq(X0, 0) =>"), "got: {f}");
        assert!(!f.contains(" >= "), "infix >= is not TPTP: {f}");
    }

    #[test]
    fn nat_subtraction_is_not_translated() {
        // `$difference` would not truncate at zero, so it must be refused.
        assert!(tptp_of("forall n : nat, forall m : nat, n - m >= 0").is_none());
    }

    /// True when the configured prover actually decides a trivial FOF problem
    /// here. `wsl` can spawn on a machine that has no Ubuntu-24.04 prover build
    /// (CI runners); there the run ends in `Unknown`, not `Unavailable`, so
    /// checking only for `Unavailable` would turn the skip into a failure.
    fn prover_available(cfg: &AtpConfig) -> bool {
        let trivial = "fof(a, axiom, p).\nfof(g, conjecture, p).\n";
        let ok = run_prover(trivial, cfg) == AtpOutcome::Proved;
        if !ok {
            eprintln!("skipped: prover `{}` did not decide a trivial problem (set TPT_EPROVER or TPT_VAMPIRE, or install the WSL build)", cfg.binary);
        }
        ok
    }

    #[test]
    fn eprover_in_wsl_decides_untyped_fof() {
        // Skip when WSL or the E build is not present on this machine.
        let cfg = AtpConfig::eprover_default();
        if !prover_available(&cfg) {
            return;
        }
        let valid = "fof(a, axiom, ![X]: p(X)).\nfof(g, conjecture, p(c)).\n";
        let invalid = "fof(a, axiom, p(c)).\nfof(g, conjecture, q(c)).\n";
        assert_eq!(run_prover(valid, &cfg), AtpOutcome::Proved);
        assert_eq!(run_prover(invalid, &cfg), AtpOutcome::Disproved);
    }

    fn untyped_of(src: &str) -> Option<String> {
        let term = elaborate(&parse_expr(src).unwrap()).unwrap();
        to_tptp_with(&term, Encoding::UntypedFof)
    }

    #[test]
    fn untyped_translation_uses_nat_guard_and_uninterpreted_symbols() {
        let f = untyped_of("forall n : nat, n + 1 > 0").unwrap();
        assert!(f.contains("! [X0] : (nat(X0) =>"), "got: {f}");
        assert!(f.contains("gt(add(X0, s(zero)), zero)"), "got: {f}");
        assert!(!f.contains('$'), "untyped output must not use $ symbols: {f}");
    }

    #[test]
    fn untyped_translation_refuses_bool_quantifier_and_subtraction() {
        assert!(untyped_of("forall b : bool, b or (not b)").is_none());
        assert!(untyped_of("forall n : nat, forall m : nat, n - m >= 0").is_none());
    }

    #[test]
    fn untyped_numerals_are_successor_chains() {
        assert_eq!(numeral_untyped(0).as_deref(), Some("zero"));
        assert_eq!(numeral_untyped(2).as_deref(), Some("s(s(zero))"));
        assert!(numeral_untyped(MAX_UNTYPED_NUMERAL + 1).is_none());
    }

    #[test]
    fn typed_problem_is_unchanged_by_encoding_split() {
        // The default TFF translation keeps the `$int` form the SMT and
        // vampire paths rely on.
        assert_eq!(
            tptp_of("forall n : nat, n >= 0").unwrap(),
            to_tptp_with(
                &elaborate(&parse_expr("forall n : nat, n >= 0").unwrap()).unwrap(),
                Encoding::Typed
            )
            .unwrap()
        );
    }

    #[test]
    fn eprover_untyped_proves_nat_fact_from_axioms() {
        let cfg = AtpConfig::eprover_default();
        if !prover_available(&cfg) {
            return;
        }
        let term = elaborate(&parse_expr("forall n : nat, n + 0 = n").unwrap()).unwrap();
        assert_eq!(prove_atp(&term, &cfg), AtpOutcome::Proved);
    }

    #[test]
    fn eprover_untyped_never_reports_disproved() {
        // `n > 5` fails for n = 0 in ℕ. E may find a countermodel of the
        // axioms, but that is not a counterexample over ℕ, so the verdict must
        // not be Disproved.
        let cfg = AtpConfig::eprover_default();
        let term = elaborate(&parse_expr("forall n : nat, n > 5").unwrap()).unwrap();
        let v = prove_atp(&term, &cfg);
        assert_ne!(v, AtpOutcome::Disproved);
    }

    #[test]
    fn vampire_untyped_proof_is_certified_by_the_checker() {
        let cfg = AtpConfig {
            encoding: Encoding::UntypedFof,
            ..AtpConfig::vampire_default()
        };
        if !prover_available(&cfg) {
            return;
        }
        let term = elaborate(&parse_expr("forall n : nat, n + 0 = n").unwrap()).unwrap();
        let r = prove_atp_checked(&term, &cfg);
        assert_eq!(r.outcome, AtpOutcome::Proved);
        assert!(r.is_certified(), "not certified: {:?}", r.proof);
    }

    #[test]
    fn vampire_typed_proof_is_not_certified_without_arithmetic_rules() {
        // Vampire closes this with its `evaluation` step (`$sum(X, 0) -> X`),
        // which the checker does not model. The verdict stands as an oracle
        // claim, but it is not certified.
        let cfg = AtpConfig::vampire_default();
        if !prover_available(&cfg) {
            return;
        }
        let term = elaborate(&parse_expr("forall n : nat, n + 0 = n").unwrap()).unwrap();
        let r = prove_atp_checked(&term, &cfg);
        assert_eq!(r.outcome, AtpOutcome::Proved);
        assert!(!r.is_certified());
    }

    #[test]
    fn vampire_does_not_prove_a_false_nat_claim() {
        // `n > 5` fails at n = 0. Vampire times out, so the verdict is Unknown.
        let cfg = AtpConfig::vampire_default();
        let term = elaborate(&parse_expr("forall n : nat, n > 5").unwrap()).unwrap();
        let r = prove_atp_checked(&term, &cfg);
        if r.outcome == AtpOutcome::Unavailable {
            return;
        }
        assert_ne!(r.outcome, AtpOutcome::Proved);
        assert!(!r.is_certified());
    }

    #[test]
    fn unavailable_when_binary_missing() {
        let cfg = AtpConfig {
            binary: "this-binary-should-not-exist-xyz".to_string(),
            timeout_secs: 2,
            extra_args: vec![],
            encoding: Encoding::Typed,
        };
        let term = elaborate(&parse_expr("forall n : nat, n >= 0").unwrap()).unwrap();
        assert_eq!(prove_atp(&term, &cfg), AtpOutcome::Unavailable);
    }
}
