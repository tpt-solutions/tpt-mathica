//! `/` and `%` follow Lean: `n / 0 = 0` and `n % 0 = n`. The kernel and the
//! counterexample search must agree on that.

use tpt_mathica_counterexample::{search, SearchOutcome};
use tpt_mathica_elaborator::elaborate;
use tpt_mathica_parser::parse_expr;

fn outcome(src: &str) -> SearchOutcome {
    let t = elaborate(&parse_expr(src).unwrap()).unwrap();
    search(&t, 50)
}

#[test]
fn remainder_is_below_divisor() {
    assert_eq!(outcome("forall n : nat, n % 3 < 3"), SearchOutcome::Exhausted);
}

#[test]
fn division_then_multiplication_is_bounded_by_n() {
    assert_eq!(outcome("forall n : nat, n / 2 * 2 <= n"), SearchOutcome::Exhausted);
}

#[test]
fn lean_zero_divisor_semantics() {
    assert_eq!(outcome("forall n : nat, n / 0 = 0"), SearchOutcome::Exhausted);
    assert_eq!(outcome("forall n : nat, n % 0 = n"), SearchOutcome::Exhausted);
}

#[test]
fn false_division_claim_has_counterexample() {
    assert!(matches!(
        outcome("forall n : nat, n / 2 = n"),
        SearchOutcome::Counterexample(_)
    ));
}
