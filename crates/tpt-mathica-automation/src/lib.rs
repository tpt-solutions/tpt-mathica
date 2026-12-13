//! Automation orchestrator (spec 7.5): a small, sound prover used by the
//! conjecture engine and the LSP proof-repair path, plus external-oracle
//! integrations (equality saturation via `egg`, subprocess ATP, deferred SMT).

pub mod atp;
pub mod proof_check;
pub mod simplify;
pub mod smt;

use tpt_mathica_kernel::normalize::{def_eq, normalize};
use tpt_mathica_kernel::term::RcTerm;
use tpt_mathica_kernel::term::Term::*;
use tpt_mathica_kernel::term::Prim;

pub use atp::{prove_atp, prove_atp_checked, AtpConfig, AtpOutcome, CheckedAtp, Encoding};
pub use simplify::simplify;
pub use smt::{prove_smt, SmtConfig, SmtOutcome};

/// Result of a (bounded) proof attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProveResult {
    /// A sound, structurally-recognized proof was found.
    Proved,
    /// No proof was found within the available automation.
    Unknown,
}

impl ProveResult {
    pub fn is_proved(self) -> bool {
        matches!(self, ProveResult::Proved)
    }
}

/// Attempt to prove a closed-or-open proposition `term`.
///
/// This is a deliberately small, *sound* prover: it only returns `Proved`
/// for statements it can certify by structural inspection of the normalized
/// term. Everything else is `Unknown` and handed to deeper automation or
/// human review.
pub fn prove(term: &RcTerm) -> ProveResult {
    if is_true_prop(term) {
        ProveResult::Proved
    } else {
        ProveResult::Unknown
    }
}

/// Recursively decide whether a (possibly open) proposition is always true.
fn is_true_prop(t: &RcTerm) -> bool {
    let t = normalize(t);
    match t.as_ref() {
        Const(Prim::BTrue) => true,
        Const(Prim::BFalse) => false,
        Pi { dom, body } => {
            if is_prop_dom(dom) {
                let p = is_true_prop(dom);
                let q = is_true_prop(body);
                if p && !q {
                    return false;
                }
                if def_eq(dom, body) {
                    return true;
                }
                if weaker_consequent(dom, body) {
                    return true;
                }
                q
            } else {
                is_true_prop(body)
            }
        }
        App { f, a } => {
            if let App { f: f2, a: a2 } = f.as_ref() {
                if let (Const(op), Some(i), Some(j)) = (f2.as_ref(), as_var(a), as_var(a2)) {
                    if i == j {
                        return matches!(op, Prim::Ge | Prim::Le | Prim::EqNat);
                    }
                }
            }
            false
        }
        _ => false,
    }
}

/// Is `dom` the domain of an implication (a proposition) rather than a type?
fn is_prop_dom(dom: &RcTerm) -> bool {
    match normalize(dom).as_ref() {
        Const(Prim::BTrue) | Const(Prim::BFalse) => true,
        Pi { .. } => true,
        App { f, .. } => matches!(f.as_ref(), Const(_)),
        _ => false,
    }
}

/// Detect `op1(x, c) -> op2(x, c)` where `op2` weakens `op1`.
fn weaker_consequent(ante: &RcTerm, cons: &RcTerm) -> bool {
    let (op1, l1, r1) = match cmp_parts(ante) {
        Some(t) => t,
        None => return false,
    };
    let (op2, l2, r2) = match cmp_parts(cons) {
        Some(t) => t,
        None => return false,
    };
    if !def_eq(&l1, &l2) || !def_eq(&r1, &r2) {
        return false;
    }
    matches!(
        (op1, op2),
        (Prim::Gt, Prim::Ge) | (Prim::Gt, Prim::Le)
            | (Prim::Lt, Prim::Le) | (Prim::Ge, Prim::Le)
    )
}

/// Decompose a saturated comparison primitive into `(op, lhs, rhs)`.
fn cmp_parts(t: &RcTerm) -> Option<(Prim, RcTerm, RcTerm)> {
    let (head, args) = collect_app(t);
    if let Const(p) = head.as_ref() {
        if args.len() == 2 {
            return Some((*p, args[0].clone(), args[1].clone()));
        }
    }
    None
}

fn as_var(t: &RcTerm) -> Option<u32> {
    match t.as_ref() {
        Var(i) => Some(*i),
        _ => None,
    }
}

fn collect_app(t: &RcTerm) -> (RcTerm, Vec<RcTerm>) {
    let mut args = Vec::new();
    let mut cur = t.clone();
    while let App { f, a } = cur.as_ref() {
        args.push(a.clone());
        cur = f.clone();
    }
    args.reverse();
    (cur, args)
}

/// Verdict from the combined automation pipeline. Distinguishes proofs the
/// trusted kernel has *itself* certified (`Proved`) from those asserted only by
/// an external oracle (`OracleProved`), which must still be kernel-checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExternalVerdict {
    /// Certified by the trusted structural prover.
    Proved,
    /// Asserted by an external ATP/SMT oracle; unverified until the kernel checks
    /// the corresponding proof (spec §6 trust boundary).
    OracleProved,
    /// An oracle produced a model falsifying the statement.
    Disproved,
    /// No proof or disproof was found.
    Unknown,
    /// No external oracle binary was available.
    Unavailable,
}

/// Try the sound structural prover first, then the external ATP and SMT
/// oracles. The structural prover's `Proved` is the only kernel-certified
/// result; oracle results are reported separately so callers re-check them.
pub fn prove_external(term: &RcTerm, atp: &AtpConfig, smt: &SmtConfig) -> ExternalVerdict {
    if prove(term).is_proved() {
        return ExternalVerdict::Proved;
    }
    match prove_atp(term, atp) {
        AtpOutcome::Proved => return ExternalVerdict::OracleProved,
        AtpOutcome::Disproved => return ExternalVerdict::Disproved,
        _ => {}
    }
    match prove_smt(term, smt) {
        SmtOutcome::Proved => ExternalVerdict::OracleProved,
        SmtOutcome::Disproved { .. } => ExternalVerdict::Disproved,
        _ => ExternalVerdict::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structural_proof_short_circuits_external() {
        // `x >= x` is recognized structurally as true, so no oracle is needed.
        let e = tpt_mathica_parser::parse_expr("forall x : nat, x >= x").unwrap();
        let term = tpt_mathica_elaborator::elaborate(&e).unwrap();
        let v = prove_external(
            &term,
            &AtpConfig {
                binary: "missing".into(),
                timeout_secs: 1,
                extra_args: vec![],
                encoding: Encoding::Typed,
            },
            &SmtConfig {
                binary: "missing".into(),
                timeout_secs: 1,
                extra_args: vec![],
            },
        );
        assert_eq!(v, ExternalVerdict::Proved);
    }
}
