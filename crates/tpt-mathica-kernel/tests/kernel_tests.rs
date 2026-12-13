use std::rc::Rc;

use tpt_mathica_kernel::level::Level;
use tpt_mathica_kernel::term::{Prim, RcTerm, Term};
use tpt_mathica_kernel::Context;
use tpt_mathica_kernel::{check, infer};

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
    assert!(tpt_mathica_kernel::equality::def_eq(&added, &two));
    assert!(!tpt_mathica_kernel::equality::def_eq(&nat_ty(), &bool_ty()));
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

#[test]
fn arithmetic_and_comparison_prims_are_binary() {
    // `add 1 2 : Nat` and `gt 1 2 : Bool` must type-check with both arguments.
    let add = Term::apps(Term::const_(Prim::Add), &[Term::nat(1), Term::nat(2)]);
    assert_eq!(infer(&Context::new(), &add).unwrap(), nat_ty());
    let gt = Term::apps(Term::const_(Prim::Gt), &[Term::nat(1), Term::nat(2)]);
    assert_eq!(infer(&Context::new(), &gt).unwrap(), bool_ty());
    let eq = Term::apps(Term::const_(Prim::EqNat), &[Term::nat(1), Term::nat(1)]);
    assert_eq!(infer(&Context::new(), &eq).unwrap(), bool_ty());
}

#[test]
fn deep_numeral_eq_and_drop() {
    // Regression: unary numerals of depth NUMERAL_DEPTH must compare and drop
    // without overflowing the test-thread stack (see .cargo/config.toml).
    let a = Term::nat(NUMERAL_DEPTH);
    let b = Term::nat(NUMERAL_DEPTH);
    assert!(a == b);
    assert_eq!(Term::as_nat(&a), Some(NUMERAL_DEPTH));
    drop(a);
    drop(b);
}
/// Depth used by `deep_numeral_eq_and_drop`.
const NUMERAL_DEPTH: u64 = 2000;
