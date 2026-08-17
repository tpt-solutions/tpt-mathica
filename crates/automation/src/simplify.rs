//! Equality-saturation based simplification of arithmetic/logic kernel terms
//! (spec 7.5), implemented with the `egg` library.

use egg::{define_language, rewrite, AstSize, Extractor, Id, RecExpr, Runner, Rewrite};

use kernel::term::Term::{self, *};
use kernel::term::{Prim, RcTerm};

define_language! {
    pub enum MExpr {
        Num(u64),
        Var(u32),
        B(bool),
        "+" = Add(MExpr, MExpr),
        "*" = Mul(MExpr, MExpr),
        "-" = Sub(MExpr, MExpr),
        ">" = Gt(MExpr, MExpr),
        ">=" = Ge(MExpr, MExpr),
        "<" = Lt(MExpr, MExpr),
        "<=" = Le(MExpr, MExpr),
        "eq" = Eq(MExpr, MExpr),
        "and" = And(MExpr, MExpr),
        "or" = Or(MExpr, MExpr),
        "not" = Not(MExpr),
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
                        Prim::Add => MExpr::Add(l, r),
                        Prim::Mul => MExpr::Mul(l, r),
                        Prim::Sub => MExpr::Sub(l, r),
                        Prim::Gt => MExpr::Gt(l, r),
                        Prim::Ge => MExpr::Ge(l, r),
                        Prim::Lt => MExpr::Lt(l, r),
                        Prim::Le => MExpr::Le(l, r),
                        Prim::EqNat => MExpr::Eq(l, r),
                        Prim::And => MExpr::And(l, r),
                        Prim::Or => MExpr::Or(l, r),
                        _ => return None,
                    };
                    return Some(out.add(node));
                }
            }
            if let Const(Prim::Not) = f.as_ref() {
                let e = to_egg(a, out)?;
                return Some(out.add(MExpr::Not(e)));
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
        MExpr::Add(l, r) => Term::app(Term::app(c(Prim::Add), egg_to_term(expr, *l)), egg_to_term(expr, *r)),
        MExpr::Mul(l, r) => Term::app(Term::app(c(Prim::Mul), egg_to_term(expr, *l)), egg_to_term(expr, *r)),
        MExpr::Sub(l, r) => Term::app(Term::app(c(Prim::Sub), egg_to_term(expr, *l)), egg_to_term(expr, *r)),
        MExpr::Gt(l, r) => Term::app(Term::app(c(Prim::Gt), egg_to_term(expr, *l)), egg_to_term(expr, *r)),
        MExpr::Ge(l, r) => Term::app(Term::app(c(Prim::Ge), egg_to_term(expr, *l)), egg_to_term(expr, *r)),
        MExpr::Lt(l, r) => Term::app(Term::app(c(Prim::Lt), egg_to_term(expr, *l)), egg_to_term(expr, *r)),
        MExpr::Le(l, r) => Term::app(Term::app(c(Prim::Le), egg_to_term(expr, *l)), egg_to_term(expr, *r)),
        MExpr::Eq(l, r) => Term::app(Term::app(c(Prim::EqNat), egg_to_term(expr, *l)), egg_to_term(expr, *r)),
        MExpr::And(l, r) => Term::app(Term::app(c(Prim::And), egg_to_term(expr, *l)), egg_to_term(expr, *r)),
        MExpr::Or(l, r) => Term::app(Term::app(c(Prim::Or), egg_to_term(expr, *l)), egg_to_term(expr, *r)),
        MExpr::Not(x) => Term::app(c(Prim::Not), egg_to_term(expr, *x)),
    }
}

fn rules() -> Vec<Rewrite<MExpr, ()>> {
    vec![
        rewrite!("comm-add"; "(+ ?a ?b)" => "(+ ?b ?a)"),
        rewrite!("comm-mul"; "(* ?a ?b)" => "(* ?b ?a)"),
        rewrite!("add-zero-r"; "(+ ?a (Num 0))" => "?a"),
        rewrite!("add-zero-l"; "(+ (Num 0) ?a)" => "?a"),
        rewrite!("mul-zero"; "(* ?a (Num 0))" => "(Num 0)"),
        rewrite!("mul-one"; "(* ?a (Num 1))" => "?a"),
        rewrite!("sub-zero"; "(- ?a (Num 0))" => "?a"),
        rewrite!("gt-self"; "(> ?a ?a)" => "(B false)"),
        rewrite!("ge-self"; "(>= ?a ?a)" => "(B true)"),
        rewrite!("lt-self"; "(< ?a ?a)" => "(B false)"),
        rewrite!("le-self"; "(<= ?a ?a)" => "(B true)"),
        rewrite!("eq-self"; "(eq ?a ?a)" => "(B true)"),
        rewrite!("and-true"; "(and ?a (B true))" => "?a"),
        rewrite!("and-false"; "(and ?a (B false))" => "(B false)"),
        rewrite!("or-true"; "(or ?a (B true))" => "(B true)"),
        rewrite!("or-false"; "(or ?a (B false))" => "?a"),
        rewrite!("not-true"; "(not (B true))" => "(B false)"),
        rewrite!("not-false"; "(not (B false))" => "(B true)"),
    ]
}

/// Equality-saturate and simplify an arithmetic/logic kernel term.
pub fn simplify(term: &RcTerm) -> RcTerm {
    match term_to_egg(term) {
        Some(expr) => {
            let runner = Runner::<MExpr, ()>::default().with_expr(&expr).run(&rules());
            let root = runner.roots[0];
            let extractor = Extractor::new(runner.egraph, AstSize);
            let (_cost, best) = extractor.extract(root);
            egg_to_term(&best, root)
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
    use kernel::term::Term;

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
}
