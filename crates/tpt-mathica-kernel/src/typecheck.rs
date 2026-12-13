use std::rc::Rc;

use crate::context::Context;
use crate::error::KernelError;
use crate::level::Level;
use crate::normalize::{def_eq, normalize, universe_of, whnf};
use crate::prim::prim_type;
use crate::term::Term::{self, *};
use crate::term::RcTerm;

/// Infer the type of `t` in context `ctx`.
pub fn infer(ctx: &Context, t: &RcTerm) -> Result<RcTerm, KernelError> {
    match t.as_ref() {
        Var(i) => ctx
            .lookup(*i)
            .cloned()
            .ok_or(KernelError::UnboundVariable(*i)),
        Sort(l) => Ok(Term::sort(l.succ())),
        Const(p) => Ok(prim_type(*p)),
        Nat => Ok(Term::sort(Level::zero())),
        Zero => Ok(Rc::new(Nat)),
        Succ(x) => {
            // A layer has type `Nat` exactly when its argument does, so a numeral
            // chain needs only its base checked. Walking it avoids one stack frame
            // per layer.
            let mut base: &RcTerm = x;
            while let Succ(inner) = base.as_ref() {
                base = inner;
            }
            let xt = infer(ctx, base)?;
            if def_eq(&xt, &Rc::new(Nat)) {
                Ok(Rc::new(Nat))
            } else {
                Err(KernelError::InvalidSucc)
            }
        }
        Pi { dom, body } => {
            let dt = infer(ctx, dom)?;
            let dl = universe_of(&dt)?;
            let mut ctx2 = ctx.clone();
            // `Context::push` lifts every entry (and the new domain) by one, which
            // is the standard de Bruijn context-extension step.
            ctx2.push(dom.clone());
            let bt = infer(&ctx2, body)?;
            let bl = universe_of(&bt)?;
            Ok(Term::sort(dl.max(bl)))
        }
        Lam { dom, body } => {
            let dt = infer(ctx, dom)?;
            universe_of(&dt)?;
            let mut ctx2 = ctx.clone();
            ctx2.push(dom.clone());
            let bt = infer(&ctx2, body)?;
            Ok(Term::pi(dom.clone(), bt))
        }
        App { f, a } => {
            let ft = infer(ctx, f)?;
            let ft = whnf(&ft);
            let at = infer(ctx, a)?;
            match ft.as_ref() {
                Pi { dom, body } => {
                    if subtype(&at, dom) {
                        Ok(subst_infer(body, a))
                    } else {
                        Err(KernelError::DomainMismatch {
                            expected: format!("{:?}", dom),
                            found: format!("{:?}", at),
                        })
                    }
                }
                _ => Err(KernelError::NotAFunction),
            }
        }
        Eq { ty, lhs, rhs } => {
            let tyt = infer(ctx, ty)?;
            universe_of(&tyt)?;
            let lt = infer(ctx, lhs)?;
            let rt = infer(ctx, rhs)?;
            if def_eq(&lt, ty) && def_eq(&rt, ty) {
                Ok(Term::sort(Level::zero()))
            } else {
                Err(KernelError::EqualityTypeMismatch)
            }
        }
        Refl { ty, tm } => {
            // `refl tm : tm = tm` only when `tm` actually inhabits `ty`.
            let tm_ty = infer(ctx, tm)?;
            if !def_eq(&tm_ty, ty) {
                return Err(KernelError::InvalidRefl);
            }
            Ok(Term::eq(ty.clone(), tm.clone(), tm.clone()))
        }
        And { a, b } => {
            expect_prop(ctx, a)?;
            expect_prop(ctx, b)?;
            Ok(Term::sort(Level::zero()))
        }
        AndIntro { a, b, left, right } => {
            let lt = infer(ctx, left)?;
            if !def_eq(&lt, a) {
                return Err(KernelError::DomainMismatch {
                    expected: format!("{:?}", a),
                    found: format!("{:?}", lt),
                });
            }
            let rt = infer(ctx, right)?;
            if !def_eq(&rt, b) {
                return Err(KernelError::DomainMismatch {
                    expected: format!("{:?}", b),
                    found: format!("{:?}", rt),
                });
            }
            Ok(Term::and(a.clone(), b.clone()))
        }
        AndElimLeft { a, b, p } => {
            let pt = infer(ctx, p)?;
            if !def_eq(&pt, &Term::and(a.clone(), b.clone())) {
                return Err(KernelError::DomainMismatch {
                    expected: format!("{:?}", Term::and(a.clone(), b.clone())),
                    found: format!("{:?}", pt),
                });
            }
            Ok(a.clone())
        }
        AndElimRight { a, b, p } => {
            let pt = infer(ctx, p)?;
            if !def_eq(&pt, &Term::and(a.clone(), b.clone())) {
                return Err(KernelError::DomainMismatch {
                    expected: format!("{:?}", Term::and(a.clone(), b.clone())),
                    found: format!("{:?}", pt),
                });
            }
            Ok(b.clone())
        }
        Or { a, b } => {
            expect_prop(ctx, a)?;
            expect_prop(ctx, b)?;
            Ok(Term::sort(Level::zero()))
        }
        OrIntroLeft { a, b, p } => {
            let pt = infer(ctx, p)?;
            if !def_eq(&pt, a) {
                return Err(KernelError::DomainMismatch {
                    expected: format!("{:?}", a),
                    found: format!("{:?}", pt),
                });
            }
            Ok(Term::or(a.clone(), b.clone()))
        }
        OrIntroRight { a, b, p } => {
            let pt = infer(ctx, p)?;
            if !def_eq(&pt, b) {
                return Err(KernelError::DomainMismatch {
                    expected: format!("{:?}", b),
                    found: format!("{:?}", pt),
                });
            }
            Ok(Term::or(a.clone(), b.clone()))
        }
        OrElim {
            a,
            b,
            c,
            f,
            g,
            p,
        } => {
            let ft = infer(ctx, f)?;
            let ft = whnf(&ft);
            let (fdom, fbody) = expect_pi(&ft)?;
            // `fbody` lives under the function binder: lower it before comparing with `c`.
            if !def_eq(&fdom, a) || !def_eq(&crate::normalize::shift(&fbody, -1, 0), c) {
                return Err(KernelError::DomainMismatch {
                    expected: format!("({:?}) -> {:?}", a, c),
                    found: format!("{:?}", ft),
                });
            }
            let gt = infer(ctx, g)?;
            let gt = whnf(&gt);
            let (gdom, gbody) = expect_pi(&gt)?;
            if !def_eq(&gdom, b) || !def_eq(&crate::normalize::shift(&gbody, -1, 0), c) {
                return Err(KernelError::DomainMismatch {
                    expected: format!("({:?}) -> {:?}", b, c),
                    found: format!("{:?}", gt),
                });
            }
            let pt = infer(ctx, p)?;
            if !def_eq(&pt, &Term::or(a.clone(), b.clone())) {
                return Err(KernelError::DomainMismatch {
                    expected: format!("{:?}", Term::or(a.clone(), b.clone())),
                    found: format!("{:?}", pt),
                });
            }
            Ok(c.clone())
        }
        Fin(_) => Ok(Term::sort(Level::zero())),
        // A hole is only ever inspected before it is solved; it is always
        // eliminated by the assembler before reaching the trusted `check`.
        Hole(_) => Ok(Term::sort(Level::zero())),
    }
}

/// Require `t` to be a proposition (inhabiting `Type 0`).
fn expect_prop(ctx: &Context, t: &RcTerm) -> Result<(), KernelError> {
    let ty = infer(ctx, t)?;
    match normalize(&ty).as_ref() {
        Term::Sort(l) if l.0 == 0 => Ok(()),
        other => Err(KernelError::ExpectedSort(format!("{:?}", other))),
    }
}

/// Require `t` to be a function type, returning its domain and body.
fn expect_pi(t: &RcTerm) -> Result<(RcTerm, RcTerm), KernelError> {
    match t.as_ref() {
        Term::Pi { dom, body } => Ok((dom.clone(), body.clone())),
        _ => Err(KernelError::NotAFunction),
    }
}

fn subst_infer(body: &RcTerm, a: &RcTerm) -> RcTerm {
    crate::normalize::subst(body, a, 0)
}

/// Check that `t` has type `expected` in `ctx`.
pub fn check(ctx: &Context, t: &RcTerm, expected: &RcTerm) -> Result<(), KernelError> {
    let inferred = infer(ctx, t)?;
    if def_eq(&inferred, expected) {
        Ok(())
    } else {
        Err(KernelError::DomainMismatch {
            expected: format!("{:?}", expected),
            found: format!("{:?}", inferred),
        })
    }
}

/// Cumulative subtyping used for argument checks: `Sort l <: Sort m` when
/// `l <= m`, and `Pi` is covariant in its codomain (domains must agree).
pub fn subtype(a: &RcTerm, b: &RcTerm) -> bool {
    if def_eq(a, b) {
        return true;
    }
    let (na, nb) = (normalize(a), normalize(b));
    match (na.as_ref(), nb.as_ref()) {
        (Sort(l), Sort(m)) => l <= m,
        (Pi { dom: d1, body: b1 }, Pi { dom: d2, body: b2 }) => {
            def_eq(d1, d2) && subtype(b1, b2)
        }
        _ => false,
    }
}
