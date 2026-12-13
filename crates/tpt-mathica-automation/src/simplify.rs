//! Equality-saturation based simplification of arithmetic/logic kernel terms
//! (spec 7.5), implemented with the `egg` library.

use std::rc::Rc;

use egg::{define_language, rewrite, AstSize, Extractor, Id, RecExpr, Runner, Rewrite};

use tpt_mathica_kernel::term::Term::{self, *};
use tpt_mathica_kernel::term::{Prim, RcTerm};

define_language! {
    pub enum MExpr {
        Num(u64),
        Var(u32),
        B(bool),
        "+" = Add([Id; 2]),
        "*" = Mul([Id; 2]),
        "-" = Sub([Id; 2]),
        "/" = Div([Id; 2]),
        "%" = Mod([Id; 2]),
        ">" = Gt([Id; 2]),
        ">=" = Ge([Id; 2]),
        "<" = Lt([Id; 2]),
        "<=" = Le([Id; 2]),
        "eq" = Eq([Id; 2]),
        "and" = And([Id; 2]),
        "or" = Or([Id; 2]),
        "not" = Not([Id; 1]),
    }
}

fn term_to_egg(t: &RcTerm) -> Option<RecExpr<MExpr>> {
    let mut expr = RecExpr::default();
    to_egg(t, &mut expr)?;
    Some(expr)
}

fn to_egg(t: &RcTerm, out: &mut RecExpr<MExpr>) -> Option<Id> {
    match t.as_ref() {
        Var(i) => Some(out.add(MExpr::Var(*i))),
        Const(Prim::BTrue) => Some(out.add(MExpr::B(true))),
        Const(Prim::BFalse) => Some(out.add(MExpr::B(false))),
        Zero => Some(out.add(MExpr::Num(0))),
        Succ(_) => {
            let n = Term::as_nat(t)?;
            Some(out.add(MExpr::Num(n)))
        }
        App { f, a } => {
            if let App { f: f2, a: a2 } = f.as_ref() {
                if let Const(p) = f2.as_ref() {
                    let l = to_egg(a2, out)?;
                    let r = to_egg(a, out)?;
                    let node = match p {
                        Prim::Add => MExpr::Add([l, r]),
                        Prim::Mul => MExpr::Mul([l, r]),
                        Prim::Sub => MExpr::Sub([l, r]),
                        Prim::Div => MExpr::Div([l, r]),
                        Prim::Mod => MExpr::Mod([l, r]),
                        Prim::Gt => MExpr::Gt([l, r]),
                        Prim::Ge => MExpr::Ge([l, r]),
                        Prim::Lt => MExpr::Lt([l, r]),
                        Prim::Le => MExpr::Le([l, r]),
                        Prim::EqNat => MExpr::Eq([l, r]),
                        Prim::And => MExpr::And([l, r]),
                        Prim::Or => MExpr::Or([l, r]),
                        _ => return None,
                    };
                    return Some(out.add(node));
                }
            }
            if let Const(Prim::Not) = f.as_ref() {
                let e = to_egg(a, out)?;
                return Some(out.add(MExpr::Not([e])));
            }
            None
        }
        _ => None,
    }
}

fn egg_to_term(expr: &RecExpr<MExpr>, id: Id) -> RcTerm {
    let c = |p: Prim| Term::const_(p);
    match &expr[id] {
        MExpr::Num(n) => Term::nat(*n),
        MExpr::Var(i) => Term::var(*i),
        MExpr::B(true) => c(Prim::BTrue),
        MExpr::B(false) => c(Prim::BFalse),
        MExpr::Add([l, r]) => {
            Term::app(Term::app(c(Prim::Add), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::Mul([l, r]) => {
            Term::app(Term::app(c(Prim::Mul), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::Sub([l, r]) => {
            Term::app(Term::app(c(Prim::Sub), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::Div([l, r]) => {
            Term::app(Term::app(c(Prim::Div), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::Mod([l, r]) => {
            Term::app(Term::app(c(Prim::Mod), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::Gt([l, r]) => {
            Term::app(Term::app(c(Prim::Gt), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::Ge([l, r]) => {
            Term::app(Term::app(c(Prim::Ge), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::Lt([l, r]) => {
            Term::app(Term::app(c(Prim::Lt), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::Le([l, r]) => {
            Term::app(Term::app(c(Prim::Le), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::Eq([l, r]) => {
            Term::app(Term::app(c(Prim::EqNat), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::And([l, r]) => {
            Term::app(Term::app(c(Prim::And), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::Or([l, r]) => {
            Term::app(Term::app(c(Prim::Or), egg_to_term(expr, *l)), egg_to_term(expr, *r))
        }
        MExpr::Not([x]) => Term::app(c(Prim::Not), egg_to_term(expr, *x)),
    }
}

fn rules() -> Vec<Rewrite<MExpr, ()>> {
    vec![
        rewrite!("comm-add"; "(+ ?a ?b)" => "(+ ?b ?a)"),
        rewrite!("comm-mul"; "(* ?a ?b)" => "(* ?b ?a)"),
        rewrite!("add-zero-r"; "(+ ?a 0)" => "?a"),
        rewrite!("add-zero-l"; "(+ 0 ?a)" => "?a"),
        rewrite!("mul-zero"; "(* ?a 0)" => "0"),
        rewrite!("mul-one"; "(* ?a 1)" => "?a"),
        rewrite!("sub-zero"; "(- ?a 0)" => "?a"),
        rewrite!("gt-self"; "(> ?a ?a)" => "false"),
        rewrite!("ge-self"; "(>= ?a ?a)" => "true"),
        rewrite!("lt-self"; "(< ?a ?a)" => "false"),
        rewrite!("le-self"; "(<= ?a ?a)" => "true"),
        rewrite!("eq-self"; "(eq ?a ?a)" => "true"),
        rewrite!("and-true"; "(and ?a true)" => "?a"),
        rewrite!("and-false"; "(and ?a false)" => "false"),
        rewrite!("or-true"; "(or ?a true)" => "true"),
        rewrite!("or-false"; "(or ?a false)" => "?a"),
        rewrite!("not-true"; "(not true)" => "false"),
        rewrite!("not-false"; "(not false)" => "true"),
    ]
}

/// Equality-saturate and simplify an arithmetic/logic kernel term.
pub fn simplify(term: &RcTerm) -> RcTerm {
    match term_to_egg(term) {
        Some(expr) => {
            let runner = Runner::<MExpr, ()>::default().with_expr(&expr).run(&rules());
            let root = runner.roots[0];
            let extractor = Extractor::new(&runner.egraph, AstSize);
            let (_cost, best) = extractor.find_best(root);
            let best_root = Id::from(best.as_ref().len() - 1);
            egg_to_term(&best, best_root)
        }
        None => simplify_rec(term),
    }
}

fn simplify_rec(term: &RcTerm) -> RcTerm {
    match term.as_ref() {
        Pi { dom, body } => Term::pi(simplify(dom), simplify(body)),
        Lam { dom, body } => Term::lam(simplify(dom), simplify(body)),
        App { f, a } => Term::app(simplify(f), simplify(a)),
        Succ(x) => Term::succ(simplify(x)),
        Eq { ty, lhs, rhs } => Term::eq(simplify(ty), simplify(lhs), simplify(rhs)),
        Refl { ty, tm } => Term::refl(simplify(ty), simplify(tm)),
        other => Rc::new(other.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_mathica_kernel::term::Term;

    #[test]
    fn simplifies_arithmetic_identity() {
        let t = Term::app(
            Term::app(Term::const_(Prim::Add), Term::var(0)),
            Term::nat(0),
        );
        let s = simplify(&t);
        assert_eq!(s, Term::var(0));
    }

    #[test]
    fn simplifies_comparison_self() {
        let t = Term::app(
            Term::app(Term::const_(Prim::Ge), Term::var(0)),
            Term::var(0),
        );
        let s = simplify(&t);
        assert_eq!(s, Term::const_(Prim::BTrue));
    }

    #[test]
    fn simplifies_nested_arithmetic() {
        // (x + 0) * 1  ->  x
        let inner = Term::app(
            Term::app(Term::const_(Prim::Add), Term::var(0)),
            Term::nat(0),
        );
        let t = Term::app(Term::app(Term::const_(Prim::Mul), inner), Term::nat(1));
        let s = simplify(&t);
        assert_eq!(s, Term::var(0));
    }
}
