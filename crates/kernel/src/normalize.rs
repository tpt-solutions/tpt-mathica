use std::rc::Rc;

use crate::error::KernelError;
use crate::level::Level;
use crate::prim::{prim_arity, prim_reduce};
use crate::term::RcTerm;
use crate::term::Term::*;
use crate::term::Prim;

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
        Succ(x) => Rc::new(Succ(shift(x, delta, cutoff))),
        Eq { ty, lhs, rhs } => Rc::new(Eq {
            ty: shift(ty, delta, cutoff),
            lhs: shift(lhs, delta, cutoff),
            rhs: shift(rhs, delta, cutoff),
        }),
        Refl { ty, tm } => Rc::new(Refl {
            ty: shift(ty, delta, cutoff),
            tm: shift(tm, delta, cutoff),
        }),
    }
}

/// Substitute `value` for de Bruijn index `0` (relative to `cutoff`).
pub fn subst(t: &RcTerm, value: &RcTerm, cutoff: u32) -> RcTerm {
    match t.as_ref() {
        Var(i) => {
            if *i == cutoff {
                value.clone()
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
        Succ(x) => Rc::new(Succ(subst(x, value, cutoff))),
        Eq { ty, lhs, rhs } => Rc::new(Eq {
            ty: subst(ty, value, cutoff),
            lhs: subst(lhs, value, cutoff),
            rhs: subst(rhs, value, cutoff),
        }),
        Refl { ty, tm } => Rc::new(Refl {
            ty: subst(ty, value, cutoff),
            tm: subst(tm, value, cutoff),
        }),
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
        Pi { dom, body } => Rc::new(Pi {
            dom: normalize(dom),
            body: normalize(body),
        }),
        Lam { dom, body } => Rc::new(Lam {
            dom: normalize(dom),
            body: normalize(body),
        }),
        App { f, a } => {
            let inner = Rc::new(App {
                f: normalize(f),
                a: normalize(a),
            });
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
