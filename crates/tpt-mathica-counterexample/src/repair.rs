//! Suggested repairs for a falsified conjecture (spec §13, §9.4).
//!
//! Given a conjecture that failed (a counterexample was found), we mine the
//! hypothesis for a numeric comparison `x op k` and generate strengthened
//! variants (`x > k+1`, `x >= k+1`, ...). Each candidate is re-checked; those
//! with no counterexample within the search bound are offered as repairs.

use crate::search::search;
use tpt_mathica_parser::ast::{BinOp, Exp};
use tpt_mathica_parser::ast::Exp::*;

type Hyp = (String, BinOp, u64, Option<Box<Exp>>);

/// Extract a `(variable, op, constant, consequent)` hypothesis from a
/// conjecture: either a bare comparison or the antecedent of an implication.
/// Descends through outer binders (`forall`/`fun`).
pub fn hypothesis_of(exp: &Exp) -> Option<Hyp> {
    match exp {
        Exp::Forall(_, _, b) | Exp::Fun(_, _, b) => hypothesis_of(b),
        Arrow(p, q) => comparison_var_num(p).map(|(v, op, k)| (v, op, k, Some(q.clone()))),
        other => comparison_var_num(other).map(|(v, op, k)| (v, op, k, None)),
    }
}

fn comparison_var_num(e: &Exp) -> Option<(String, BinOp, u64)> {
    if let Bin(op, l, r) = e {
        if let (Var(v), Num(k)) = (l.as_ref(), r.as_ref()) {
            return Some((v.clone(), *op, *k));
        }
    }
    None
}

fn build_repairs(h: &Hyp) -> Vec<Exp> {
    let (v, op, k, q) = h;
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();

    let variants: Vec<(BinOp, u64)> = vec![
        (BinOp::Gt, k + 1),
        (BinOp::Gt, k + 2),
        (BinOp::Ge, *k),
        (BinOp::Ge, k + 1),
        (BinOp::Ge, k + 2),
        (BinOp::Lt, k.saturating_sub(1)),
        (BinOp::Lt, k.saturating_sub(2)),
        (BinOp::Le, *k),
        (BinOp::Le, k.saturating_sub(1)),
    ];

    for (no, nk) in variants {
        if no == *op && nk == *k {
            continue;
        }
        if !seen.insert((no, nk)) {
            continue;
        }
        let cmp = Bin(no, Box::new(Var(v.clone())), Box::new(Num(nk)));
        let inner = match q {
            Some(qq) => Arrow(Box::new(cmp), qq.clone()),
            None => cmp,
        };
        // Re-wrap as a full conjecture over the same variable.
        out.push(Exp::Forall(v.clone(), Box::new(Exp::Nat), Box::new(inner)));
    }
    out
}

/// Return repaired conjectures (as surface expressions) that have no
/// counterexample within `bound`.
pub fn suggest_repairs(conj: &Exp, bound: u64) -> Vec<Exp> {
    let Some(h) = hypothesis_of(conj) else {
        return Vec::new();
    };
    let candidates = build_repairs(&h);
    let mut accepted = Vec::new();
    for cand in candidates {
        if let Ok(term) = tpt_mathica_elaborator::elaborate(&cand) {
            if matches!(search(&term, bound), crate::search::SearchOutcome::Exhausted) {
                accepted.push(cand);
                if accepted.len() >= 3 {
                    break;
                }
            }
        }
    }
    accepted
}
