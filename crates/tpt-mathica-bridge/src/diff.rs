//! Differential testing: evaluate the spec and the implementation on the same
//! inputs, then shrink any disagreement.

use tpt_mathica_counterexample::stress::{domain, enumerate, literals, shrink, StressOpts, VarTy};
use tpt_mathica_counterexample::{eval, Assignment, Env, EvalError, Val};

use crate::exec::Executable;
use crate::spec::SpecFn;

#[derive(Debug, Clone, Copy)]
pub struct BridgeOpts {
    /// Maximum number of input vectors to try.
    pub cases: u64,
    /// Bit width for the spec's arithmetic.
    pub width: u32,
    /// Exhaustive range `0..=bound` for each parameter.
    pub bound: u64,
    pub seed: u64,
}

impl Default for BridgeOpts {
    fn default() -> Self {
        BridgeOpts {
            cases: 500,
            width: 64,
            bound: 20,
            seed: 0x5EED,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeVerdict {
    /// Spec and implementation agree on every compared input.
    Agrees,
    /// They disagree. `minimal` is the shrunk input, with both results there.
    Mismatch {
        witness: Assignment,
        minimal: Assignment,
        spec: Val,
        implementation: Val,
    },
    /// The implementation could not be run, or the spec could not be evaluated.
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeReport {
    pub function: String,
    pub verdict: BridgeVerdict,
    /// Inputs where both sides produced a result and were compared.
    pub compared: u64,
    /// Inputs where the spec overflowed the width and were skipped.
    pub spec_overflow_skipped: u64,
    /// First input that overflowed the width.
    pub first_overflow: Option<Assignment>,
}

/// Run the differential test for `f` against `exec`.
pub fn differential(f: &SpecFn, exec: &dyn Executable, opts: &BridgeOpts) -> BridgeReport {
    let stress = StressOpts {
        bound: opts.bound,
        cases: opts.cases,
        width: opts.width,
        seed: opts.seed,
    };
    let mut lits = Vec::new();
    literals(&f.body, &mut lits);
    let vars: Vec<(String, Vec<Val>)> = f
        .params
        .iter()
        .map(|p| (p.clone(), domain(VarTy::Nat, &lits, &stress)))
        .collect();

    let mut compared = 0u64;
    let mut skipped = 0u64;
    let mut first_overflow: Option<Assignment> = None;
    let mut mismatch: Option<(Assignment, Val, Val)> = None;
    let mut failure: Option<String> = None;

    enumerate(&vars, &stress, |a| {
        let env: Env = a.iter().cloned().collect();
        match eval(&f.body, &env, opts.width) {
            Err(EvalError::Overflow) => {
                skipped += 1;
                first_overflow.get_or_insert_with(|| a.clone());
                true
            }
            Err(e) => {
                failure = Some(format!("spec evaluation failed: {e}"));
                false
            }
            Ok(sv) => match exec.call(&nat_args(a)) {
                Err(e) => {
                    failure = Some(e.to_string());
                    false
                }
                Ok(iv) => {
                    compared += 1;
                    if sv == iv {
                        true
                    } else {
                        mismatch = Some((a.clone(), sv, iv));
                        false
                    }
                }
            },
        }
    });

    let verdict = if let Some(msg) = failure {
        BridgeVerdict::Failed(msg)
    } else if let Some((witness, _, _)) = mismatch.clone() {
        // Shrink while the two sides still disagree.
        let minimal = shrink(&vars, &witness, &mut |a| disagrees(f, exec, opts, a));
        let (spec, implementation) = results(f, exec, opts, &minimal).unwrap_or((Val::Nat(0), Val::Nat(0)));
        BridgeVerdict::Mismatch {
            witness,
            minimal,
            spec,
            implementation,
        }
    } else {
        BridgeVerdict::Agrees
    };

    BridgeReport {
        function: f.name.clone(),
        verdict,
        compared,
        spec_overflow_skipped: skipped,
        first_overflow,
    }
}

fn nat_args(a: &Assignment) -> Vec<u128> {
    a.iter()
        .map(|(_, v)| match v {
            Val::Nat(n) => *n,
            Val::Bool(b) => *b as u128,
        })
        .collect()
}

/// Both results for one input, if both sides produce one.
fn results(
    f: &SpecFn,
    exec: &dyn Executable,
    opts: &BridgeOpts,
    a: &Assignment,
) -> Option<(Val, Val)> {
    let env: Env = a.iter().cloned().collect();
    let sv = eval(&f.body, &env, opts.width).ok()?;
    let iv = exec.call(&nat_args(a)).ok()?;
    Some((sv, iv))
}

fn disagrees(f: &SpecFn, exec: &dyn Executable, opts: &BridgeOpts, a: &Assignment) -> bool {
    matches!(results(f, exec, opts, a), Some((s, i)) if s != i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::ClosureExec;
    use crate::spec::parse_def;

    fn spec(line: &str) -> SpecFn {
        parse_def(line).unwrap()
    }

    #[test]
    fn correct_implementation_agrees() {
        let f = spec("def f (a b : Nat) : Nat := a * 2 + b");
        let imp = ClosureExec(|x: &[u128]| Val::Nat(x[0] * 2 + x[1]));
        let r = differential(&f, &imp, &BridgeOpts::default());
        assert_eq!(r.verdict, BridgeVerdict::Agrees);
        assert!(r.compared > 0);
    }

    #[test]
    fn planted_off_by_one_is_found_and_shrunk() {
        // The implementation forgets the +1 when a > 10.
        let f = spec("def f (a : Nat) : Nat := a + 1");
        let imp = ClosureExec(|x: &[u128]| Val::Nat(if x[0] > 10 { x[0] } else { x[0] + 1 }));
        let r = differential(&f, &imp, &BridgeOpts::default());
        match r.verdict {
            BridgeVerdict::Mismatch { minimal, spec, implementation, .. } => {
                assert_eq!(minimal, vec![("a".to_string(), Val::Nat(11))]);
                assert_eq!(spec, Val::Nat(12));
                assert_eq!(implementation, Val::Nat(11));
            }
            other => panic!("expected mismatch, got {other:?}"),
        }
    }

    #[test]
    fn spec_overflow_is_skipped_not_compared() {
        let f = spec("def sq (x : Nat) : Nat := x * x");
        let imp = ClosureExec(|x: &[u128]| Val::Nat(x[0].wrapping_mul(x[0]) & u64::MAX as u128));
        let r = differential(&f, &imp, &BridgeOpts::default());
        assert_eq!(r.verdict, BridgeVerdict::Agrees);
        assert!(r.spec_overflow_skipped > 0);
        assert!(r.first_overflow.is_some());
    }
}
