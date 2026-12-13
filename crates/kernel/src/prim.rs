use std::rc::Rc;

use crate::term::{Prim, Prim as P};
use crate::term::Term::{self, *};
use crate::term::RcTerm;
use crate::level::Level;

/// The type of a primitive constant.
pub fn prim_type(p: Prim) -> RcTerm {
    let nat = || Rc::new(Nat);
    let bool = || Rc::new(Const(P::BoolTy));
    let nat_nat_to_nat = || pi_to(nat(), pi_to(nat(), nat()));
    let nat_nat_to_bool = || pi_to(nat(), pi_to(nat(), bool()));
    let bool_to_bool = || pi_to(bool(), bool());
    let bool_bool_to_bool = || pi_to(bool(), pi_to(bool(), bool()));

    match p {
        P::BoolTy => Term::sort(Level::zero()),
        P::BTrue | P::BFalse => bool(),
        P::Add | P::Mul | P::Sub | P::Div | P::Mod => nat_nat_to_nat(),
        P::Gt | P::Ge | P::Lt | P::Le | P::EqNat => nat_nat_to_bool(),
        P::And | P::Or => bool_bool_to_bool(),
        P::Not => bool_to_bool(),
        P::NatRec => nat_rec_type(),
        P::Transport => transport_type(),
        P::SigmaTy => sigma_type(),
        P::ListTy => pi_to(Term::sort(Level::zero()), Term::sort(Level::zero())),
        P::Nil => nil_type(),
        P::Cons => cons_type(),
        P::ListRec => list_rec_type(),
    }
}

/// `Sigma : (A : Type 1) -> (A -> Type 1) -> Type 1`. Universes are cumulative
/// (`Type 0 : Type 1`), so `Sigma` over `Type 0` or `Nat` lands in `Type 1`: the
/// predicative rule "a Sigma lives at the maximum level of its parts".
fn sigma_type() -> RcTerm {
    let t1 = Term::sort(Level(1));
    let mut b = Builder::new();
    b.pi("A", t1.clone(), |b| {
        let fam = Term::pi(b.var("A"), t1.clone());
        b.pi("B", fam, |_| t1.clone())
    })
}

/// `nil : (A : Type) -> List A`
fn nil_type() -> RcTerm {
    let mut b = Builder::new();
    b.pi("A", Term::sort(Level::zero()), |b| Term::list(b.var("A")))
}

/// `cons : (A : Type) -> (hd : A) -> (tl : List A) -> List A`
fn cons_type() -> RcTerm {
    let mut b = Builder::new();
    b.pi("A", Term::sort(Level::zero()), |b| {
        let a = b.var("A");
        b.pi("hd", a, |b| {
            b.pi("tl", Term::list(b.var("A")), |b| Term::list(b.var("A")))
        })
    })
}

/// `ListRec : (A : Type) -> (P : List A -> Type) -> P (nil A) ->
///   ((hd : A) -> (tl : List A) -> P tl -> P (cons A hd tl)) -> (xs : List A) -> P xs`
fn list_rec_type() -> RcTerm {
    let t0 = Term::sort(Level::zero());
    let mut b = Builder::new();
    b.pi("A", t0.clone(), |b| {
        let mot_ty = Term::pi(Term::list(b.var("A")), t0.clone());
        b.pi("P", mot_ty, |b| {
            let nil_ty = b.app(b.var("P"), Term::nil(b.var("A")));
            b.pi("z", nil_ty, |b| {
                let cons_ty = b.pi("hd", b.var("A"), |b| {
                    b.pi("tl", Term::list(b.var("A")), |b| {
                        let ih = b.app(b.var("P"), b.var("tl"));
                        b.pi("ih", ih, |b| {
                            b.app(
                                b.var("P"),
                                Term::cons(b.var("A"), b.var("hd"), b.var("tl")),
                            )
                        })
                    })
                });
                b.pi("s", cons_ty, |b| {
                    b.pi("xs", Term::list(b.var("A")), |b| b.app(b.var("P"), b.var("xs")))
                })
            })
        })
    })
}

/// Split an application spine `f a1 .. an` into `(f, [a1, .., an])`.
fn spine(t: &RcTerm) -> (RcTerm, Vec<RcTerm>) {
    let mut args = Vec::new();
    let mut cur = t.clone();
    while let App { f, a } = cur.as_ref() {
        args.push(a.clone());
        let next = f.clone();
        cur = next;
    }
    args.reverse();
    (cur, args)
}

fn pi_to(dom: RcTerm, cod: RcTerm) -> RcTerm {
    Term::pi(dom, cod)
}

/// Arity (number of arguments) at which a primitive becomes computable.
pub fn prim_arity(p: Prim) -> usize {
    match p {
        P::BoolTy | P::BTrue | P::BFalse => 0,
        P::Not => 1,
        P::Add | P::Mul | P::Sub | P::Div | P::Mod | P::Gt | P::Ge | P::Lt | P::Le | P::And | P::Or | P::EqNat => 2,
        P::NatRec => 4,
        P::ListRec => 5,
        P::Cons => 3,
        P::ListTy | P::Nil => 1,
        P::SigmaTy => 2,
        P::Transport => 0,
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
        P::Div => {
            let (a, b) = (Term::as_nat(&args[0])?, Term::as_nat(&args[1])?);
            Some(Term::nat(a.checked_div(b).unwrap_or(0)))
        }
        P::Mod => {
            let (a, b) = (Term::as_nat(&args[0])?, Term::as_nat(&args[1])?);
            Some(Term::nat(a.checked_rem(b).unwrap_or(a)))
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
        // NatRec P z s 0       ~> z
        // NatRec P z s (succ k) ~> s k (NatRec P z s k)
        P::NatRec => match args[3].as_ref() {
            Zero => Some(args[1].clone()),
            Succ(k) => {
                let rec = Term::nat_rec(args[0].clone(), args[1].clone(), args[2].clone(), k.clone());
                Some(Term::apps(args[2].clone(), &[k.clone(), rec]))
            }
            _ => None,
        },
        // ListRec A P z s (nil A)          ~> z
        // ListRec A P z s (cons A hd tl)   ~> s hd tl (ListRec A P z s tl)
        P::ListRec => {
            let (head, xargs) = spine(&args[4]);
            match head.as_ref() {
                Const(P::Nil) => Some(args[2].clone()),
                Const(P::Cons) if xargs.len() == 3 => {
                    let (hd, tl) = (&xargs[1], &xargs[2]);
                    let rec = Term::list_rec(
                        args[0].clone(),
                        args[1].clone(),
                        args[2].clone(),
                        args[3].clone(),
                        tl.clone(),
                    );
                    Some(Term::apps(args[3].clone(), &[hd.clone(), tl.clone(), rec]))
                }
                _ => None,
            }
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
                // Named binder so `P (succ n)` is built under the `ih` binder.
                b.pi("ih", pn, |b| b.app(b.var("P"), Term::succ(b.var("n"))))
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
