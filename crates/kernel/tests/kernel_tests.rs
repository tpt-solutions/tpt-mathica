use std::rc::Rc;

use kernel::level::Level;
use kernel::term::{Prim, RcTerm, Term};
use kernel::Context;
use kernel::{check, infer};

fn rc(t: Term) -> RcTerm {
    Rc::new(t)
}

fn nat_ty() -> RcTerm {
    rc(Term::Nat)
}
fn bool_ty() -> RcTerm {
    rc(Term::Const(Prim::BoolTy))
}

#[test]
fn sort_formation() {
    assert_eq!(
        infer(&Context::new(), &Term::sort(Level::zero())).unwrap(),
        Term::sort(Level::zero().succ())
    );
}

#[test]
fn nat_is_a_type() {
    assert_eq!(
        infer(&Context::new(), &nat_ty()).unwrap(),
        Term::sort(Level::zero())
    );
    assert_eq!(infer(&Context::new(), &rc(Term::Zero)).unwrap(), nat_ty());
    assert_eq!(
        infer(&Context::new(), &Term::succ(rc(Term::Zero))).unwrap(),
        nat_ty()
    );
}

#[test]
fn succ_requires_nat() {
    assert!(infer(
        &Context::new(),
        &Term::succ(rc(Term::Const(Prim::BTrue)))
    )
    .is_err());
}

#[test]
fn identity_function_types() {
    let id = Term::lam(nat_ty(), rc(Term::Var(0)));
    assert_eq!(
        infer(&Context::new(), &id).unwrap(),
        Term::pi(nat_ty(), rc(Term::Nat))
    );
}

#[test]
fn pi_is_a_type() {
    let arr = Term::pi(nat_ty(), rc(Term::Nat));
    assert_eq!(
        infer(&Context::new(), &arr).unwrap(),
        Term::sort(Level::zero())
    );
}

#[test]
fn refl_is_well_typed() {
    let r = Term::refl(nat_ty(), rc(Term::Zero));
    assert_eq!(
        infer(&Context::new(), &r).unwrap(),
        Term::eq(nat_ty(), rc(Term::Zero), rc(Term::Zero))
    );
}

#[test]
fn refl_rejects_wrong_type() {
    let r = Term::refl(bool_ty(), rc(Term::Zero));
    assert!(infer(&Context::new(), &r).is_err());
}

#[test]
fn eq_formation_requires_inhabitance() {
    let ok = Term::eq(nat_ty(), rc(Term::Zero), rc(Term::Zero));
    assert_eq!(
        infer(&Context::new(), &ok).unwrap(),
        Term::sort(Level::zero())
    );
    let bad = Term::eq(bool_ty(), rc(Term::Zero), rc(Term::Zero));
    assert!(infer(&Context::new(), &bad).is_err());
}

#[test]
fn application_reduces() {
    let f = Term::lam(nat_ty(), Term::succ(rc(Term::Var(0))));
    let app = Term::app(f, rc(Term::Zero));
    assert_eq!(infer(&Context::new(), &app).unwrap(), nat_ty());
}

#[test]
fn application_of_non_function_fails() {
    assert!(infer(&Context::new(), &Term::app(rc(Term::Nat), rc(Term::Zero))).is_err());
}

#[test]
fn definitional_equality_basic() {
    let one = Term::succ(rc(Term::Zero));
    let two = Term::succ(Term::succ(rc(Term::Zero)));
    let added = Term::app(
        Term::app(rc(Term::Const(Prim::Add)), one.clone()),
        one.clone(),
    );
    assert!(kernel::equality::def_eq(&added, &two));
    assert!(!kernel::equality::def_eq(&nat_ty(), &bool_ty()));
}

#[test]
fn check_accepts_well_typed_refl() {
    let r = Term::refl(nat_ty(), rc(Term::Zero));
    let expected = Term::eq(nat_ty(), rc(Term::Zero), rc(Term::Zero));
    assert!(check(&Context::new(), &r, &expected).is_ok());
}

#[test]
fn contexts_bind_variables() {
    let mut ctx = Context::new();
    ctx.push(nat_ty());
    assert_eq!(infer(&ctx, &rc(Term::Var(0))).unwrap(), nat_ty());
    assert!(infer(&ctx, &rc(Term::Var(1))).is_err());
}
