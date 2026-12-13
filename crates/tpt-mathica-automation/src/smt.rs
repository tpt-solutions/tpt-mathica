//! Deferred SMT integration (spec §7.5, Phase 3 item 3).
//!
//! Rather than linking a native SMT solver, the conjecture is translated to an
//! SMT-LIB2 benchmark and checked by an external solver (`z3` by default, `cvc5`
//! as an alternative) invoked as a subprocess. The solver is treated as an
//! *oracle*: an `unsat` answer means the statement is valid, but the trusted
//! Rust kernel must still certify any proof that is finally accepted (spec §6).
//! A `sat` answer yields a model, which we surface as a counterexample hint.

use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use tpt_mathica_kernel::term::{Prim, RcTerm, Term};

/// Configuration for the SMT solver subprocess.
#[derive(Debug, Clone)]
pub struct SmtConfig {
    /// Executable name or path (`z3`, `cvc5`, ...).
    pub binary: String,
    /// Wall-clock timeout in seconds; the child is killed afterwards.
    pub timeout_secs: u64,
    /// Extra arguments passed verbatim to the solver.
    pub extra_args: Vec<String>,
}

impl Default for SmtConfig {
    fn default() -> Self {
        SmtConfig {
            binary: "z3".to_string(),
            timeout_secs: 15,
            extra_args: vec!["-in".to_string()],
        }
    }
}

impl SmtConfig {
    /// cvc5 reading SMT-LIB2 from stdin. `--produce-models` is needed for the
    /// `(get-model)` command; without it cvc5 still prints `sat`/`unsat`, but
    /// adds an error line.
    pub fn cvc5() -> Self {
        SmtConfig {
            binary: "cvc5".to_string(),
            timeout_secs: 15,
            extra_args: vec![
                "--lang".to_string(),
                "smt2".to_string(),
                "--produce-models".to_string(),
            ],
        }
    }
}

/// Result of running several solvers on the same statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrossCheck {
    /// Every solver that answered agreed on this verdict.
    Agreed(SmtOutcome),
    /// Solvers returned contradictory verdicts (`Proved` vs `Disproved`).
    /// Treated as untrusted: nothing is accepted from this.
    Conflict,
    /// No solver answered definitively.
    Inconclusive,
}

/// Run each solver in turn and combine their verdicts. `Proved` is returned
/// only when no solver disagrees; a `Proved`/`Disproved` split is a `Conflict`.
pub fn cross_check(term: &RcTerm, cfgs: &[SmtConfig]) -> CrossCheck {
    let mut verdicts = Vec::new();
    for cfg in cfgs {
        if let v @ (SmtOutcome::Proved | SmtOutcome::Disproved { .. }) = prove_smt(term, cfg) {
            verdicts.push(v);
        }
    }
    let proved = verdicts.iter().any(|v| matches!(v, SmtOutcome::Proved));
    let disproved = verdicts
        .iter()
        .any(|v| matches!(v, SmtOutcome::Disproved { .. }));
    match (proved, disproved) {
        (true, true) => CrossCheck::Conflict,
        (true, false) => CrossCheck::Agreed(SmtOutcome::Proved),
        (false, true) => {
            let model = verdicts
                .into_iter()
                .find_map(|v| match v {
                    SmtOutcome::Disproved { model } => Some(model),
                    _ => None,
                })
                .unwrap_or_default();
            CrossCheck::Agreed(SmtOutcome::Disproved { model })
        }
        (false, false) => CrossCheck::Inconclusive,
    }
}

/// Verdict returned by the SMT oracle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmtOutcome {
    /// Solver reported `unsat`: the negated goal has no model (statement valid).
    Proved,
    /// Solver reported `sat`: a model falsifying the statement was found.
    Disproved { model: Vec<(String, String)> },
    /// Solver reported `unknown` or the problem shape is unsupported.
    Unknown,
    /// The solver binary could not be launched on this machine.
    Unavailable,
}

// ---------------------------------------------------------------------------
// SMT-LIB2 translation
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Translator {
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

    fn formula(&mut self, t: &RcTerm) -> Option<String> {
        match t.as_ref() {
            Term::Const(Prim::BTrue) => Some("true".to_string()),
            Term::Const(Prim::BFalse) => Some("false".to_string()),
            Term::Var(i) => self.var_name(*i).map(|s| s.to_string()),
            Term::App { f, a } => self.app_formula(f, a),
            Term::Eq { lhs, rhs, .. } => {
                let l = self.value(lhs)?;
                let r = self.value(rhs)?;
                Some(format!("(= {l} {r})"))
            }
            Term::Pi { dom, body } => self.pi(dom, body),
            _ => None,
        }
    }

    fn app_formula(&mut self, f: &RcTerm, a: &RcTerm) -> Option<String> {
        if let Term::App { f: f2, a: a2 } = f.as_ref() {
            if let Term::Const(p) = f2.as_ref() {
                return match p {
                    Prim::Gt => Some(self.bin(">", a2, a)?),
                    Prim::Ge => Some(self.bin(">=", a2, a)?),
                    Prim::Lt => Some(self.bin("<", a2, a)?),
                    Prim::Le => Some(self.bin("<=", a2, a)?),
                    Prim::EqNat => Some(self.bin("=", a2, a)?),
                    Prim::And => {
                        let l = self.formula(a2)?;
                        let r = self.formula(a)?;
                        Some(format!("(and {l} {r})"))
                    }
                    Prim::Or => {
                        let l = self.formula(a2)?;
                        let r = self.formula(a)?;
                        Some(format!("(or {l} {r})"))
                    }
                    _ => None,
                };
            }
        }
        if let Term::Const(Prim::Not) = f.as_ref() {
            let inner = self.formula(a)?;
            return Some(format!("(not {inner})"));
        }
        None
    }

    fn bin(&mut self, op: &str, l: &RcTerm, r: &RcTerm) -> Option<String> {
        let l = self.value(l)?;
        let r = self.value(r)?;
        Some(format!("({op} {l} {r})"))
    }

    fn pi(&mut self, dom: &RcTerm, body: &RcTerm) -> Option<String> {
        match dom.as_ref() {
            Term::Nat | Term::Const(Prim::BoolTy) => {
                let name = self.fresh();
                let sort = if matches!(dom.as_ref(), Term::Nat) {
                    "Int"
                } else {
                    "Bool"
                };
                self.env.push(name.clone());
                let b = self.formula(body)?;
                self.env.pop();
                // A nat is an Int restricted to be non-negative: without this
                // guard the solver would quantify over all integers.
                if matches!(dom.as_ref(), Term::Nat) {
                    Some(format!("(forall (({name} {sort})) (=> (>= {name} 0) {b}))"))
                } else {
                    Some(format!("(forall (({name} {sort})) {b})"))
                }
            }
            _ => {
                let d = self.formula(dom)?;
                let name = self.fresh();
                self.env.push(name);
                let b = self.formula(body)?;
                self.env.pop();
                Some(format!("(=> {d} {b})"))
            }
        }
    }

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
                            Prim::Add => "+",
                            Prim::Mul => "*",
                            // Nat subtraction truncates at zero in the kernel.
                            Prim::Sub => {
                                return Some(format!(
                                    "(ite (>= (- {l} {r}) 0) (- {l} {r}) 0)"
                                ))
                            }
                            // Lean semantics: n / 0 = 0 and n % 0 = n. SMT-LIB
                            // leaves `div`/`mod` by zero unspecified, so guard it.
                            // For non-negative operands `div`/`mod` agree with
                            // floor division and remainder.
                            Prim::Div => {
                                return Some(format!("(ite (= {r} 0) 0 (div {l} {r}))"))
                            }
                            Prim::Mod => {
                                return Some(format!("(ite (= {r} 0) {l} (mod {l} {r}))"))
                            }
                            _ => return None,
                        };
                        return Some(format!("({op} {l} {r})"));
                    }
                }
                None
            }
            _ => None,
        }
    }
}

/// Translate a kernel conjecture into an SMT-LIB2 formula, or `None` for an
/// unsupported problem shape.
pub fn to_smtlib(term: &RcTerm) -> Option<String> {
    let mut tr = Translator::default();
    tr.formula(term)
}

// ---------------------------------------------------------------------------
// Solver invocation
// ---------------------------------------------------------------------------

/// Ask the configured SMT solver to prove `term` (by checking that its negation
/// is unsatisfiable).
pub fn prove_smt(term: &RcTerm, cfg: &SmtConfig) -> SmtOutcome {
    let formula = match to_smtlib(term) {
        Some(f) => f,
        None => return SmtOutcome::Unknown,
    };
    // Prove P by asserting (not P) and checking unsatisfiability.
    let script = format!(
        "(set-logic ALL)\n(assert (not {formula}))\n(check-sat)\n(get-model)\n"
    );
    run_solver(&script, cfg)
}

fn run_solver(script: &str, cfg: &SmtConfig) -> SmtOutcome {
    let mut cmd = Command::new(&cfg.binary);
    cmd.args(&cfg.extra_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child: Child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return SmtOutcome::Unavailable,
    };

    if let Some(mut stdin) = child.stdin.take() {
        if stdin.write_all(script.as_bytes()).is_err() {
            let _ = child.kill();
            return SmtOutcome::Unknown;
        }
    }

    let deadline = Instant::now() + Duration::from_secs(cfg.timeout_secs);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    return SmtOutcome::Unknown;
                }
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => {
                let _ = child.kill();
                return SmtOutcome::Unknown;
            }
        }
    };

    let output = match child.wait_with_output() {
        Ok(o) => o,
        Err(_) => return SmtOutcome::Unknown,
    };
    if !status.success() && output.stdout.is_empty() && output.stderr.is_empty() {
        return SmtOutcome::Unavailable;
    }

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    parse_smt(&stdout)
}

/// Parse an SMT-LIB2 solver response, including a best-effort model parse.
fn parse_smt(stdout: &str) -> SmtOutcome {
    let sat = stdout.lines().find_map(|line| {
        let t = line.trim();
        if t == "unsat" || t == "sat" || t == "unknown" {
            Some(t)
        } else {
            None
        }
    });

    match sat {
        Some("unsat") => SmtOutcome::Proved,
        Some("sat") => SmtOutcome::Disproved {
            model: parse_model(stdout),
        },
        _ => SmtOutcome::Unknown,
    }
}

/// Best-effort extraction of `(define-fun NAME () Int VALUE)` assignments from a
/// `get-model` response, used as a counterexample hint.
fn parse_model(stdout: &str) -> Vec<(String, String)> {
    let mut model = Vec::new();
    let mut tokens = stdout.split_whitespace().peekable();
    while let Some(tok) = tokens.next() {
        if tok == "(define-fun" {
            if let Some(name) = tokens.next() {
                // Skip the parameter list "()" and the sort.
                let mut depth = 0i32;
                let mut saw_sort = false;
                for look in tokens.by_ref() {
                    if look.contains('(') {
                        depth += look.matches('(').count() as i32;
                    }
                    if look.contains(')') {
                        depth -= look.matches(')').count() as i32;
                    }
                    if depth <= 0 && look.contains(')') {
                        saw_sort = true;
                        break;
                    }
                }
                if saw_sort {
                    if let Some(value) = tokens.next() {
                        let v = value.trim_matches(')').to_string();
                        model.push((name.to_string(), v));
                    }
                }
            }
        }
    }
    model
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_mathica_elaborator::elaborate;
    use tpt_mathica_parser::parse_expr;

    fn smt_of(src: &str) -> Option<String> {
        let e = parse_expr(src).unwrap();
        let term = elaborate(&e).unwrap();
        to_smtlib(&term)
    }

    #[test]
    fn translates_forall_quantifier() {
        let f = smt_of("forall n : nat, n >= 0").unwrap();
        assert!(f.contains("(forall ((X0 Int))"), "got: {f}");
        assert!(f.contains("(>= X0 0)"), "got: {f}");
    }

    #[test]
    fn translates_implication_and_arith() {
        let f = smt_of("forall n : nat, n > 0 -> n * n > n").unwrap();
        assert!(f.contains("(=>"), "got: {f}");
        assert!(f.contains("(* X0 X0)"), "got: {f}");
    }

    #[test]
    fn translates_boolean_connectives() {
        let f = smt_of("forall b : bool, b or (not b)").unwrap();
        assert!(f.contains("(forall ((X0 Bool))"), "got: {f}");
        assert!(f.contains("(or"), "got: {f}");
        assert!(f.contains("(not"), "got: {f}");
    }

    #[test]
    fn unsupported_shape_returns_none() {
        // An arithmetic expression used where a proposition is expected cannot be
        // translated to an SMT-LIB2 formula.
        let e = parse_expr("forall n : nat, n + 1").unwrap();
        let term = elaborate(&e).unwrap();
        assert!(to_smtlib(&term).is_none());
    }

    /// Run a solver on a statement. Returns `None` (and the caller skips) when
    /// that solver is not installed.
    fn solver_verdict(cfg: &SmtConfig, src: &str) -> Option<SmtOutcome> {
        let term = elaborate(&parse_expr(src).unwrap()).unwrap();
        match prove_smt(&term, cfg) {
            SmtOutcome::Unavailable => None,
            v => Some(v),
        }
    }

    fn solvers() -> Vec<SmtConfig> {
        vec![SmtConfig::default(), SmtConfig::cvc5()]
    }

    #[test]
    fn solvers_prove_nat_nonnegativity() {
        // Before the non-negativity guard, solvers saw this as a claim over all Ints.
        for cfg in solvers() {
            let Some(v) = solver_verdict(&cfg, "forall n : nat, n >= 0") else { continue };
            assert_eq!(v, SmtOutcome::Proved, "solver {}", cfg.binary);
        }
    }

    #[test]
    fn solvers_respect_truncated_nat_subtraction() {
        // Kernel `-` saturates at zero, so `n - m >= 0` holds for all nats.
        for cfg in solvers() {
            let Some(v) = solver_verdict(&cfg, "forall n : nat, forall m : nat, n - m >= 0")
            else {
                continue;
            };
            assert_eq!(v, SmtOutcome::Proved, "solver {}", cfg.binary);
        }
    }

    #[test]
    fn solvers_disprove_false_arithmetic_with_model() {
        for cfg in solvers() {
            let Some(v) = solver_verdict(&cfg, "forall n : nat, n > 0 -> n * n > n") else {
                continue;
            };
            match v {
                SmtOutcome::Disproved { .. } => {}
                other => panic!("solver {}: expected Disproved, got {other:?}", cfg.binary),
            }
        }
    }

    #[test]
    fn solvers_follow_lean_division_by_zero() {
        // n / 0 = 0 and n % 0 = n, and the remainder bound when the divisor is non-zero.
        let cases = [
            ("forall n : nat, n / 0 = 0", SmtOutcome::Proved),
            ("forall n : nat, n % 0 = n", SmtOutcome::Proved),
            (
                "forall n : nat, forall m : nat, (m = 0) or (n % m < m)",
                SmtOutcome::Proved,
            ),
        ];
        for cfg in solvers() {
            for (src, expected) in &cases {
                let Some(v) = solver_verdict(&cfg, src) else { continue };
                assert_eq!(&v, expected, "solver {}: {src}", cfg.binary);
            }
        }
    }

    #[test]
    fn solvers_disprove_false_division_claim() {
        for cfg in solvers() {
            let Some(v) = solver_verdict(&cfg, "forall n : nat, n / 2 = n") else { continue };
            assert!(
                matches!(v, SmtOutcome::Disproved { .. }),
                "solver {}: got {v:?}",
                cfg.binary
            );
        }
    }

    #[test]
    fn cross_check_agrees_or_is_inconclusive() {
        let term = elaborate(&parse_expr("forall n : nat, n >= 0").unwrap()).unwrap();
        let cfgs = solvers();
        let available: Vec<_> = cfgs
            .iter()
            .filter(|c| prove_smt(&term, c) != SmtOutcome::Unavailable)
            .cloned()
            .collect();
        if available.is_empty() {
            return;
        }
        assert_eq!(
            cross_check(&term, &available),
            CrossCheck::Agreed(SmtOutcome::Proved)
        );
    }

    #[test]
    fn unavailable_when_binary_missing() {
        let cfg = SmtConfig {
            binary: "this-binary-should-not-exist-xyz".to_string(),
            timeout_secs: 2,
            extra_args: vec![],
        };
        let term = elaborate(&parse_expr("forall n : nat, n >= 0").unwrap()).unwrap();
        assert_eq!(prove_smt(&term, &cfg), SmtOutcome::Unavailable);
    }
}
