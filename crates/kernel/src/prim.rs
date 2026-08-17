use std::rc::Rc;

use crate::term::{Prim, Prim as P};
use crate::term::Term::{self, *};
use crate::term::RcTerm;
use crate::level::Level;

/// The type of a primitive constant.
pub fn prim_type(p: Prim) -> RcTerm {
    let nat = || Rc::new(Nat);
    let bool = || Rc::new(Const(P::BoolTy));
    let nat_to_nat = || pi_to(nat(), nat());
    let nat_to_bool = || pi_to(nat(), bool());
    let bool_to_bool = || pi_to(bool(), bool());
    let bool_bool_to_bool = || pi_to(bool(), pi_to(bool(), bool()));

    match p {
        P::BoolTy => Term::sort(Level::zero()),
        P::BTrue | P::BFalse => bool(),
        P::Add | P::Mul | P::Sub => nat_to_nat(),
        P::Gt | P::Ge | P::Lt | P::Le | P::EqNat => nat_to_bool(),
        P::And | P::Or => bool_bool_to_bool(),
        P::Not => bool_to_bool(),
        P::NatRec => nat_rec_type(),
        P::Transport => transport_type(),
    }
}

fn pi_to(dom: RcTerm, cod: RcTerm) -> RcTerm {
    Term::pi(dom, cod)
}

/// Arity (number of arguments) at which a primitive becomes computable.
pub fn prim_arity(p: Prim) -> usize {
    match p {
        P::BoolTy | P::BTrue | P::BFalse => 0,
        P::Not => 1,
        P::Add | P::Mul | P::Sub | P::Gt | P::Ge | P::Lt | P::Le | P::And | P::Or | P::EqNat => 2,
        P::NatRec | P::Transport => 0,
    }
}

/// Compute the primitive if all arguments are closed values.
pub fn prim_reduce(p: Prim, args: &[RcTerm]) -> Option<RcTerm> {
    match p {
        P::Add => {
            let (a, b) = (Term::as_nat(&args[0])?, Term::as_nat(&args[1])?);
            Some(Term::nat(a + b))
        }
        P::Mul => {
            let (a, b) = (Term::as_nat(&args[0])?, Term::as_nat(&args[1])?);
            Some(Term::nat(a * b))
        }
        P::Sub => {
            let (a, b) = (Term::as_nat(&args[0])?, Term::as_nat(&args[1])?);
            Some(Term::nat(a.saturating_sub(b)))
        }
        P::Gt => {
            let (a, b) = (Term::as_nat(&args[0])?, Term::as_nat(&args[1])?);
            Some(Term::bool(a > b))
        }
        P::Ge => {
            let (a, b) = (Term::as_nat(&args[0])?, Term::as_nat(&args[1])?);
            Some(Term::bool(a >= b))
        }
        P::Lt => {
            let (a, b) = (Term::as_nat(&args[0])?, Term::as_nat(&args[1])?);
            Some(Term::bool(a < b))
        }
        P::Le => {
            let (a, b) = (Term::as_nat(&args[0])?, Term::as_nat(&args[1])?);
            Some(Term::bool(a <= b))
        }
        P::EqNat => {
            let (a, b) = (Term::as_nat(&args[0])?, Term::as_nat(&args[1])?);
            Some(Term::bool(a == b))
        }
        P::And => {
            let (a, b) = (as_bool(&args[0])?, as_bool(&args[1])?);
            Some(Term::bool(a && b))
        }
        P::Or => {
            let (a, b) = (as_bool(&args[0])?, as_bool(&args[1])?);
            Some(Term::bool(a || b))
        }
        P::Not => {
            let a = as_bool(&args[0])?;
            Some(Term::bool(!a))
        }
        _ => None,
    }
}

fn as_bool(t: &RcTerm) -> Option<bool> {
    match t.as_ref() {
        Term::Const(P::BTrue) => Some(true),
        Term::Const(P::BFalse) => Some(false),
        _ => None,
    }
}

/// Small named-environment builder used to construct the closed types of the
/// `NatRec` and `Transport` primitives without hand-writing de Bruijn indices.
struct Builder {
    env: Vec<String>,
}

impl Builder {
    fn new() -> Self {
        Builder { env: Vec::new() }
    }

    fn var(&self, name: &str) -> RcTerm {
        let n = self.env.len();
        for i in 0..n {
            if self.env[n - 1 - i] == name {
                return Term::var(i as u32);
            }
        }
        panic!("builder: unbound variable {name}")
    }

    fn pi(&mut self, x: &str, dom: RcTerm, body: impl FnOnce(&mut Builder) -> RcTerm) -> RcTerm {
        self.env.push(x.to_string());
        let b = body(self);
        self.env.pop();
        Term::pi(dom, b)
    }

    fn app(&self, f: RcTerm, a: RcTerm) -> RcTerm {
        Term::app(f, a)
    }
}

/// `NatRec : (P : Nat -> Type) -> P 0 -> ((n : Nat) -> P n -> P (succ n)) -> (n : Nat) -> P n`
fn nat_rec_type() -> RcTerm {
    let mut b = Builder::new();
    let nat = Rc::new(Nat);
    let t0 = Term::sort(Level::zero());
    b.pi("P", Term::pi(nat.clone(), t0.clone()), |b| {
        let p0 = b.app(b.var("P"), Rc::new(Zero));
        b.pi("z", p0, |b| {
            let stype = b.pi("n", nat.clone(), |b| {
                let pn = b.app(b.var("P"), b.var("n"));
                let psn = b.app(b.var("P"), Term::succ(b.var("n")));
                Term::pi(pn, psn)
            });
            b.pi("s", stype, |b| {
                b.pi("n", nat.clone(), |b| b.app(b.var("P"), b.var("n")))
            })
        })
    })
}

/// `transport : (A : Type) -> (P : A -> Type) -> (a b : A) -> Eq A a b -> P a -> P b`
fn transport_type() -> RcTerm {
    let mut b = Builder::new();
    let t0 = Term::sort(Level::zero());
    b.pi("A", t0.clone(), |b| {
        b.pi("P", Term::pi(b.var("A"), t0.clone()), |b| {
            b.pi("a", b.var("A"), |b| {
                b.pi("b", b.var("A"), |b| {
                    let eq = Term::eq(b.var("A"), b.var("a"), b.var("b"));
                    b.pi("e", eq, |b| {
                        let pa = b.app(b.var("P"), b.var("a"));
                        b.pi("p", pa, |b| b.app(b.var("P"), b.var("b")))
                    })
                })
            })
        })
    })
}
