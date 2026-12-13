//! Mutation rules for the conjecture engine (spec §7.7, §12 Phase 6).
//!
//! A *mutant* is a single-edit variant of a seed conjecture, produced by one of
//! four rule families:
//!
//! - **operator swap**: replace a binary operator with a related one, or swap
//!   the left/right operands of an order/arithmetic comparison;
//! - **constant generalization**: replace a numeric literal with a fresh
//!   universally-quantified variable;
//! - **hypothesis remove**: drop an implication antecedent;
//! - **hypothesis add**: strengthen the consequent with a domain hypothesis
//!   (`v > 0`) for a bound variable.
//!
//! Every mutant carries a human-readable description so the CLI can explain how
//! it was derived. The conjecture engine treats these as *candidates*: the
//! kernel and counterexample engine decide their truth.

use std::collections::HashSet;

use tpt_mathica_parser::ast::Exp::*;
use tpt_mathica_parser::ast::{BinOp, Exp};

/// The four mutation rule families.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MutationRule {
    OperatorSwap,
    ConstantGeneralization,
    HypothesisAdd,
    HypothesisRemove,
    /// The original, unmutated conjecture (used as the generation baseline).
    Original,
}

impl MutationRule {
    /// Stable label used in reports and logs.
    pub fn name(self) -> &'static str {
        match self {
            MutationRule::OperatorSwap => "operator swap",
            MutationRule::ConstantGeneralization => "constant generalization",
            MutationRule::HypothesisAdd => "hypothesis add",
            MutationRule::HypothesisRemove => "hypothesis remove",
            MutationRule::Original => "original",
        }
    }
}

/// A single-edit variant of a seed conjecture.
#[derive(Debug, Clone)]
pub struct Mutant {
    /// The mutated surface expression.
    pub expr: Exp,
    /// Which rule produced it.
    pub rule: MutationRule,
    /// Human-readable explanation of the edit.
    pub description: String,
}

/// Generate all single-edit mutants of `exp` across every rule family.
pub fn mutate(exp: &Exp) -> Vec<Mutant> {
    let mut out = Vec::new();
    out.extend(mutate_ops(exp));
    out.extend(mutate_const_generalize(exp));
    out.extend(mutate_remove_hyp(exp));
    out.extend(mutate_add_hyp(exp));
    out
}

/// `(replacement operator, swap left/right operands)`.
fn op_swaps(op: BinOp) -> Vec<(BinOp, bool)> {
    match op {
        BinOp::Add => vec![(BinOp::Mul, false), (BinOp::Sub, false)],
        BinOp::Sub => vec![(BinOp::Add, false), (BinOp::Mul, false), (BinOp::Sub, true)],
        BinOp::Mul => vec![(BinOp::Add, false), (BinOp::Sub, false)],
        BinOp::Div => vec![(BinOp::Mul, false), (BinOp::Sub, false)],
        BinOp::Mod => vec![(BinOp::Div, false), (BinOp::Sub, false)],
        BinOp::Gt => vec![(BinOp::Ge, false), (BinOp::Lt, true), (BinOp::Le, true), (BinOp::Eq, false)],
        BinOp::Ge => vec![(BinOp::Gt, false), (BinOp::Le, true), (BinOp::Eq, false)],
        BinOp::Lt => vec![(BinOp::Le, false), (BinOp::Gt, true), (BinOp::Ge, true), (BinOp::Eq, false)],
        BinOp::Le => vec![(BinOp::Lt, false), (BinOp::Ge, true), (BinOp::Eq, false)],
        BinOp::Eq => vec![(BinOp::Ge, false), (BinOp::Le, false)],
    }
}

fn mutate_ops(exp: &Exp) -> Vec<Mutant> {
    let mut out = Vec::new();
    ops_inner(exp, &mut out);
    out
}

fn ops_inner(exp: &Exp, out: &mut Vec<Mutant>) {
    match exp {
        Bin(op, l, r) => {
            for (no, swap) in op_swaps(*op) {
                let (nl, nr) = if swap {
                    (r.clone(), l.clone())
                } else {
                    (l.clone(), r.clone())
                };
                let e = Bin(no, nl, nr);
                out.push(Mutant {
                    expr: e,
                    rule: MutationRule::OperatorSwap,
                    description: format!("operator swap: `{op}` -> `{no}` in `{exp}`"),
                });
            }
            ops_inner(l, out);
            ops_inner(r, out);
        }
        Forall(_, t, b) | Fun(_, t, b) => {
            ops_inner(t, out);
            ops_inner(b, out);
        }
        Arrow(a, b) => {
            ops_inner(a, out);
            ops_inner(b, out);
        }
        App(f, a) => {
            ops_inner(f, out);
            ops_inner(a, out);
        }
        Not(e) => ops_inner(e, out),
        And(a, b) | Or(a, b) => {
            ops_inner(a, out);
            ops_inner(b, out);
        }
        _ => {}
    }
}

fn bound_names(exp: &Exp) -> HashSet<String> {
    let mut set = HashSet::new();
    bound_names_inner(exp, &mut set);
    set
}

fn bound_names_inner(exp: &Exp, set: &mut HashSet<String>) {
    match exp {
        Forall(x, t, b) | Fun(x, t, b) => {
            set.insert(x.clone());
            bound_names_inner(t, set);
            bound_names_inner(b, set);
        }
        Arrow(a, b) | App(a, b) | And(a, b) | Or(a, b) => {
            bound_names_inner(a, set);
            bound_names_inner(b, set);
        }
        Not(e) => bound_names_inner(e, set),
        _ => {}
    }
}

fn fresh_name(bound: &HashSet<String>, counter: &mut usize) -> String {
    loop {
        let candidate = format!("g{counter}");
        *counter += 1;
        if !bound.contains(&candidate) {
            return candidate;
        }
    }
}

fn wrap_forall(name: &str, inner: Exp) -> Exp {
    Forall(name.to_string(), Box::new(Exp::Nat), Box::new(inner))
}

fn mutate_const_generalize(exp: &Exp) -> Vec<Mutant> {
    let mut out = Vec::new();
    let mut counter = 0;
    let bound = bound_names(exp);
    const_gen_inner(exp, &bound, &mut counter, &mut out);
    out
}

fn const_gen_inner(exp: &Exp, bound: &HashSet<String>, counter: &mut usize, out: &mut Vec<Mutant>) {
    match exp {
        Num(_) => {
            let name = fresh_name(bound, counter);
            let e = wrap_forall(&name, exp.clone());
            out.push(Mutant {
                expr: e,
                rule: MutationRule::ConstantGeneralization,
                description: format!("generalize constant `{exp}` as variable `{name}`"),
            });
        }
        Bin(_, l, r) => {
            const_gen_inner(l, bound, counter, out);
            const_gen_inner(r, bound, counter, out);
        }
        Forall(x, t, b) | Fun(x, t, b) => {
            let mut nb = bound.clone();
            nb.insert(x.clone());
            const_gen_inner(t, &nb, counter, out);
            const_gen_inner(b, &nb, counter, out);
        }
        Arrow(a, b) => {
            const_gen_inner(a, bound, counter, out);
            const_gen_inner(b, bound, counter, out);
        }
        App(f, a) => {
            const_gen_inner(f, bound, counter, out);
            const_gen_inner(a, bound, counter, out);
        }
        Not(e) => const_gen_inner(e, bound, counter, out),
        And(a, b) | Or(a, b) => {
            const_gen_inner(a, bound, counter, out);
            const_gen_inner(b, bound, counter, out);
        }
        _ => {}
    }
}

fn mutate_remove_hyp(exp: &Exp) -> Vec<Mutant> {
    let mut out = Vec::new();
    remove_hyp_inner(exp, &mut out);
    out
}

fn remove_hyp_inner(exp: &Exp, out: &mut Vec<Mutant>) {
    match exp {
        Arrow(p, q) => {
            out.push(Mutant {
                expr: (**q).clone(),
                rule: MutationRule::HypothesisRemove,
                description: format!("remove hypothesis: drop `{p}`"),
            });
            remove_hyp_inner(p, out);
            remove_hyp_inner(q, out);
        }
        Forall(_, t, b) | Fun(_, t, b) => {
            remove_hyp_inner(t, out);
            remove_hyp_inner(b, out);
        }
        App(f, a) => {
            remove_hyp_inner(f, out);
            remove_hyp_inner(a, out);
        }
        Not(e) => remove_hyp_inner(e, out),
        Bin(_, a, b) => {
            remove_hyp_inner(a, out);
            remove_hyp_inner(b, out);
        }
        And(a, b) | Or(a, b) => {
            remove_hyp_inner(a, out);
            remove_hyp_inner(b, out);
        }
        _ => {}
    }
}

fn mutate_add_hyp(exp: &Exp) -> Vec<Mutant> {
    let scope = bound_names(exp);
    let mut out = Vec::new();
    let mut count = 0;
    for v in &scope {
        if count >= 3 {
            break;
        }
        if !contains_var(exp, v) {
            continue;
        }
        if has_top_hyp(exp, v) {
            continue;
        }
        let hyp = Bin(
            BinOp::Gt,
            Box::new(Var(v.clone())),
            Box::new(Num(0)),
        );
        let e = insert_hyp_at_consequent(exp, &hyp);
        out.push(Mutant {
            expr: e,
            rule: MutationRule::HypothesisAdd,
            description: format!("add hypothesis `{v} > 0`"),
        });
        count += 1;
    }
    out
}

/// Insert `hyp` as the outermost hypothesis of the innermost consequent,
/// preserving all binders.
fn insert_hyp_at_consequent(exp: &Exp, hyp: &Exp) -> Exp {
    match exp {
        Forall(x, t, b) => Forall(x.clone(), t.clone(), Box::new(insert_hyp_at_consequent(b, hyp))),
        Fun(x, t, b) => Fun(x.clone(), t.clone(), Box::new(insert_hyp_at_consequent(b, hyp))),
        Arrow(p, q) => Arrow(p.clone(), Box::new(insert_hyp_at_consequent(q, hyp))),
        other => Arrow(Box::new(hyp.clone()), Box::new(other.clone())),
    }
}

/// Does `exp` already begin with `v > 0` as its top-level hypothesis?
fn has_top_hyp(exp: &Exp, v: &str) -> bool {
    if let Arrow(p, _) = exp {
        if let Bin(BinOp::Gt, l, r) = p.as_ref() {
            if let (Var(lv), Num(0)) = (l.as_ref(), r.as_ref()) {
                return lv == v;
            }
        }
    }
    false
}

fn contains_var(exp: &Exp, v: &str) -> bool {
    match exp {
        Var(x) => x == v,
        Forall(_x, t, b) | Fun(_x, t, b) => contains_var(t, v) || contains_var(b, v),
        Arrow(a, b) | App(a, b) | Bin(_, a, b) | And(a, b) | Or(a, b) => {
            contains_var(a, v) || contains_var(b, v)
        }
        Not(e) => contains_var(e, v),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_mathica_parser::parse_expr;

    #[test]
    fn swaps_are_generated() {
        let e = parse_expr("forall n : nat, n > 3 -> n * n > n").unwrap();
        let ms = mutate(&e);
        assert!(ms.iter().any(|m| matches!(m.rule, MutationRule::OperatorSwap)));
        assert!(ms.iter().any(|m| matches!(m.rule, MutationRule::HypothesisRemove)));
        assert!(ms.iter().any(|m| matches!(m.rule, MutationRule::HypothesisAdd)));
        assert!(ms.iter().any(|m| matches!(m.rule, MutationRule::ConstantGeneralization)));
    }

    #[test]
    fn generalize_replaces_number_with_fresh_var() {
        let e = parse_expr("forall n : nat, n > 3 -> n * n > n").unwrap();
        let ms = mutate_const_generalize(&e);
        let m = ms.iter().find(|m| m.description.contains("generalize constant `3`")).unwrap();
        assert!(m.description.contains("variable `g0`"));
    }
}
