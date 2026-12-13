use std::rc::Rc;

use crate::error::KernelError;
use crate::level::Level;
use crate::prim::{prim_arity, prim_reduce};
use crate::term::RcTerm;
use crate::term::Term::*;
use crate::term::Prim;

/// Peel a `Succ` chain off `t`, returning the non-`Succ` base and the number of
/// `Succ` layers removed.
fn unwind_succ(t: &RcTerm) -> (RcTerm, usize) {
    let mut count = 0usize;
    let mut cur = t.clone();
    while let Succ(inner) = cur.as_ref() {
        count += 1;
        let next = inner.clone();
        cur = next;
    }
    (cur, count)
}

/// Shift free variables `>= cutoff` by `delta` (de Bruijn lifting).
pub fn shift(t: &RcTerm, delta: i64, cutoff: u32) -> RcTerm {
    match t.as_ref() {
        Var(i) => {
            if *i >= cutoff {
                Rc::new(Var((*i as i64 + delta) as u32))
            } else {
                t.clone()
            }
        }
        Sort(_) => t.clone(),
        Const(_) => t.clone(),
        Nat => t.clone(),
        Zero => t.clone(),
        Pi { dom, body } => Rc::new(Pi {
            dom: shift(dom, delta, cutoff),
            body: shift(body, delta, cutoff + 1),
        }),
        Lam { dom, body } => Rc::new(Lam {
            dom: shift(dom, delta, cutoff),
            body: shift(body, delta, cutoff + 1),
        }),
        App { f, a } => Rc::new(App {
            f: shift(f, delta, cutoff),
            a: shift(a, delta, cutoff),
        }),
        Succ(_) => {
            // Unwind numeral chains iteratively so depth does not grow with the
            // numeral's size (keeps the stack flat for large `Nat` literals).
            let (base, count) = unwind_succ(t);
            let mut r = shift(&base, delta, cutoff);
            for _ in 0..count {
                r = Rc::new(Succ(r));
            }
            r
        }
        Eq { ty, lhs, rhs } => Rc::new(Eq {
            ty: shift(ty, delta, cutoff),
            lhs: shift(lhs, delta, cutoff),
            rhs: shift(rhs, delta, cutoff),
        }),
        Refl { ty, tm } => Rc::new(Refl {
            ty: shift(ty, delta, cutoff),
            tm: shift(tm, delta, cutoff),
        }),
        And { a, b } => Rc::new(And {
            a: shift(a, delta, cutoff),
            b: shift(b, delta, cutoff),
        }),
        AndIntro { a, b, left, right } => Rc::new(AndIntro {
            a: shift(a, delta, cutoff),
            b: shift(b, delta, cutoff),
            left: shift(left, delta, cutoff),
            right: shift(right, delta, cutoff),
        }),
        AndElimLeft { a, b, p } => Rc::new(AndElimLeft {
            a: shift(a, delta, cutoff),
            b: shift(b, delta, cutoff),
            p: shift(p, delta, cutoff),
        }),
        AndElimRight { a, b, p } => Rc::new(AndElimRight {
            a: shift(a, delta, cutoff),
            b: shift(b, delta, cutoff),
            p: shift(p, delta, cutoff),
        }),
        Or { a, b } => Rc::new(Or {
            a: shift(a, delta, cutoff),
            b: shift(b, delta, cutoff),
        }),
        OrIntroLeft { a, b, p } => Rc::new(OrIntroLeft {
            a: shift(a, delta, cutoff),
            b: shift(b, delta, cutoff),
            p: shift(p, delta, cutoff),
        }),
        OrIntroRight { a, b, p } => Rc::new(OrIntroRight {
            a: shift(a, delta, cutoff),
            b: shift(b, delta, cutoff),
            p: shift(p, delta, cutoff),
        }),
        OrElim { a, b, c, f, g, p } => Rc::new(OrElim {
            a: shift(a, delta, cutoff),
            b: shift(b, delta, cutoff),
            c: shift(c, delta, cutoff),
            f: shift(f, delta, cutoff),
            g: shift(g, delta, cutoff),
            p: shift(p, delta, cutoff),
        }),
        Fin(_) | Hole(_) => t.clone(),
    }
}

/// Substitute `value` for de Bruijn index `0` (relative to `cutoff`).
pub fn subst(t: &RcTerm, value: &RcTerm, cutoff: u32) -> RcTerm {
    match t.as_ref() {
        Var(i) => {
            if *i == cutoff {
                // `value` lives outside the `cutoff` binders it now sits under,
                // so its free variables must be lifted by `cutoff`.
                shift(value, cutoff as i64, 0)
            } else if *i > cutoff {
                Rc::new(Var(i - 1))
            } else {
                t.clone()
            }
        }
        Sort(_) => t.clone(),
        Const(_) => t.clone(),
        Nat => t.clone(),
        Zero => t.clone(),
        Pi { dom, body } => Rc::new(Pi {
            dom: subst(dom, value, cutoff),
            body: subst(body, value, cutoff + 1),
        }),
        Lam { dom, body } => Rc::new(Lam {
            dom: subst(dom, value, cutoff),
            body: subst(body, value, cutoff + 1),
        }),
        App { f, a } => Rc::new(App {
            f: subst(f, value, cutoff),
            a: subst(a, value, cutoff),
        }),
        Succ(_) => {
            // Iterative over numeral chains; see `shift`.
            let (base, count) = unwind_succ(t);
            let mut r = subst(&base, value, cutoff);
            for _ in 0..count {
                r = Rc::new(Succ(r));
            }
            r
        }
        Eq { ty, lhs, rhs } => Rc::new(Eq {
            ty: subst(ty, value, cutoff),
            lhs: subst(lhs, value, cutoff),
            rhs: subst(rhs, value, cutoff),
        }),
        Refl { ty, tm } => Rc::new(Refl {
            ty: subst(ty, value, cutoff),
            tm: subst(tm, value, cutoff),
        }),
        And { a, b } => Rc::new(And {
            a: subst(a, value, cutoff),
            b: subst(b, value, cutoff),
        }),
        AndIntro { a, b, left, right } => Rc::new(AndIntro {
            a: subst(a, value, cutoff),
            b: subst(b, value, cutoff),
            left: subst(left, value, cutoff),
            right: subst(right, value, cutoff),
        }),
        AndElimLeft { a, b, p } => Rc::new(AndElimLeft {
            a: subst(a, value, cutoff),
            b: subst(b, value, cutoff),
            p: subst(p, value, cutoff),
        }),
        AndElimRight { a, b, p } => Rc::new(AndElimRight {
            a: subst(a, value, cutoff),
            b: subst(b, value, cutoff),
            p: subst(p, value, cutoff),
        }),
        Or { a, b } => Rc::new(Or {
            a: subst(a, value, cutoff),
            b: subst(b, value, cutoff),
        }),
        OrIntroLeft { a, b, p } => Rc::new(OrIntroLeft {
            a: subst(a, value, cutoff),
            b: subst(b, value, cutoff),
            p: subst(p, value, cutoff),
        }),
        OrIntroRight { a, b, p } => Rc::new(OrIntroRight {
            a: subst(a, value, cutoff),
            b: subst(b, value, cutoff),
            p: subst(p, value, cutoff),
        }),
        OrElim { a, b, c, f, g, p } => Rc::new(OrElim {
            a: subst(a, value, cutoff),
            b: subst(b, value, cutoff),
            c: subst(c, value, cutoff),
            f: subst(f, value, cutoff),
            g: subst(g, value, cutoff),
            p: subst(p, value, cutoff),
        }),
        Fin(_) | Hole(_) => t.clone(),
    }
}

/// Collect a function-application spine: `f a1 a2 ... an` -> (f, [a1..an]).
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

/// Weak-head normal form: beta reduction only. Sufficient to expose `Pi`
/// binders during type checking (primitive reduction is irrelevant there).
pub fn whnf(t: &RcTerm) -> RcTerm {
    let (head, args) = collect_app(t);
    let mut result = head;
    for arg in args {
        match result.as_ref() {
            Lam { dom: _, body } => {
                result = subst(body, &arg, 0);
            }
            _ => {
                result = Rc::new(App { f: result, a: arg });
            }
        }
    }
    result
}

/// Full normalization including primitive reduction. Used for evaluation and
/// definitional equality.
pub fn normalize(t: &RcTerm) -> RcTerm {
    match t.as_ref() {
        Var(_) | Sort(_) | Const(_) | Nat | Zero => t.clone(),
        Succ(_) => {
            // Numerals are unary chains of `Succ`/`Zero`, so a naive recursive
            // normalize would recurse to the numeral's depth. Unwind the whole
            // spine iteratively, normalize only the base, then rebuild.
            let mut count: usize = 0;
            let mut cur = t.clone();
            loop {
                match cur.as_ref() {
                    Succ(inner) => {
                        count += 1;
                        cur = inner.clone();
                    }
                    _ => break,
                }
            }
            let base = normalize(&cur);
            let mut result = base;
            for _ in 0..count {
                result = Rc::new(Succ(result));
            }
            result
        }
        Eq { ty, lhs, rhs } => Rc::new(Eq {
            ty: normalize(ty),
            lhs: normalize(lhs),
            rhs: normalize(rhs),
        }),
        Refl { ty, tm } => Rc::new(Refl {
            ty: normalize(ty),
            tm: normalize(tm),
        }),
        And { a, b } => Rc::new(And {
            a: normalize(a),
            b: normalize(b),
        }),
        AndIntro { a, b, left, right } => Rc::new(AndIntro {
            a: normalize(a),
            b: normalize(b),
            left: normalize(left),
            right: normalize(right),
        }),
        AndElimLeft { a, b, p } => Rc::new(AndElimLeft {
            a: normalize(a),
            b: normalize(b),
            p: normalize(p),
        }),
        AndElimRight { a, b, p } => Rc::new(AndElimRight {
            a: normalize(a),
            b: normalize(b),
            p: normalize(p),
        }),
        Or { a, b } => Rc::new(Or {
            a: normalize(a),
            b: normalize(b),
        }),
        OrIntroLeft { a, b, p } => Rc::new(OrIntroLeft {
            a: normalize(a),
            b: normalize(b),
            p: normalize(p),
        }),
        OrIntroRight { a, b, p } => Rc::new(OrIntroRight {
            a: normalize(a),
            b: normalize(b),
            p: normalize(p),
        }),
        OrElim { a, b, c, f, g, p } => Rc::new(OrElim {
            a: normalize(a),
            b: normalize(b),
            c: normalize(c),
            f: normalize(f),
            g: normalize(g),
            p: normalize(p),
        }),
        Fin(_) | Hole(_) => t.clone(),
        Pi { dom, body } => Rc::new(Pi {
            dom: normalize(dom),
            body: normalize(body),
        }),
        Lam { dom, body } => Rc::new(Lam {
            dom: normalize(dom),
            body: normalize(body),
        }),
        App { f, a } => {
            let nf = normalize(f);
            let na = normalize(a);
            // Beta: `(fun x => b) a ~> b[a/x]`. Needed so eliminators whose
            // cases are lambdas (e.g. `ListRec`) reduce to their results.
            if let Lam { body, .. } = nf.as_ref() {
                return normalize(&subst(body, &na, 0));
            }
            let inner = Rc::new(App { f: nf, a: na });
            if let Some(r) = reduce_app_if_prim(&inner) {
                normalize(&r)
            } else {
                inner
            }
        }
    }
}

/// If `t` is a fully-saturated primitive application over closed values,
/// reduce it.
fn reduce_app_if_prim(t: &RcTerm) -> Option<RcTerm> {
    let (head, args) = collect_app(t);
    if let Const(p) = head.as_ref() {
        if args.len() == prim_arity(*p) {
            return prim_reduce(*p, &args);
        }
    }
    None
}

/// Definitional equality: normalize both sides and compare structurally.
/// De Bruijn indices make alpha-equivalence coincide with structural equality.
pub fn def_eq(a: &RcTerm, b: &RcTerm) -> bool {
    normalize(a) == normalize(b)
}

/// The universe level of a type (if it is a `Sort`).
pub fn universe_of(ty: &RcTerm) -> Result<Level, KernelError> {
    match normalize(ty).as_ref() {
        Sort(l) => Ok(*l),
        other => Err(KernelError::ExpectedSort(format!("{:?}", other))),
    }
}

/// Denote a closed proposition as a boolean, where possible. Propositional
/// connectives and arithmetic/order primitives on `Nat`/`Bool` are interpreted
/// directly. Used by the counterexample engine.
pub fn denote(t: &RcTerm) -> Option<bool> {
    let t = normalize(t);
    match t.as_ref() {
        Const(Prim::BTrue) => Some(true),
        Const(Prim::BFalse) => Some(false),
        Pi { dom, body } => {
            // Implication / dependent product as a proposition.
            let d = denote(dom)?;
            let b = denote(body)?;
            Some(!d || b)
        }
        _ => None,
    }
}
