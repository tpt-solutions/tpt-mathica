use std::rc::Rc;

use crate::context::Context;
use crate::error::KernelError;
use crate::level::Level;
use crate::normalize::{def_eq, universe_of, whnf};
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
            let xt = infer(ctx, x)?;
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
                    if def_eq(&at, dom) {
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
            let _ = infer(ctx, tm)?;
            Ok(Term::eq(ty.clone(), tm.clone(), tm.clone()))
        }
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
