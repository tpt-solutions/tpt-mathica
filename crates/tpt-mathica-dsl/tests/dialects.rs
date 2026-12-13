//! End-to-end: the example specs translate, and the stress engine gives the
//! verdicts the examples are written to show.

use tpt_mathica_counterexample::stress::{stress_claim, StressOpts, Verdict};
use tpt_mathica_counterexample::Val;
use tpt_mathica_dsl::{dialect, logic};

const ECON: &str = include_str!("../../../examples/discount.econ");
const LOGIC: &str = include_str!("../../../examples/knights.logic");
const CRYPTO: &str = include_str!("../../../examples/caesar.crypto");

fn verdict_of(spec: &tpt_mathica_dsl::Spec, name: &str) -> Verdict {
    let p = spec.properties.iter().find(|p| p.name == name).expect("property");
    stress_claim(name, &spec.vars, &spec.rules, &p.claim, &StressOpts::default()).verdict
}

#[test]
fn econ_planted_boundary_bug_is_found_with_minimal_witness() {
    let spec = dialect("econ").unwrap().parse(ECON).unwrap();
    assert_eq!(spec.rules.len(), 2);
    assert_eq!(verdict_of(&spec, "discount_bounded"), Verdict::Holds);
    match verdict_of(&spec, "no_overcharge") {
        // The discount is 25 whenever price > 500, even when qty = 0.
        Verdict::Fails { minimal, .. } => {
            assert_eq!(minimal[0].1, Val::Nat(0), "qty");
            assert_eq!(minimal[1].1, Val::Nat(501), "price");
        }
        other => panic!("expected failure, got {other:?}"),
    }
}

#[test]
fn logic_puzzle_has_exactly_one_solution() {
    let spec = dialect("logic").unwrap().parse(LOGIC).unwrap();
    assert!(spec.solve);
    let sols = logic::solve(&spec).unwrap();
    assert_eq!(sols.len(), 1);
    assert_eq!(sols[0][0], ("A".to_string(), Val::Bool(true)));
    assert_eq!(sols[0][1], ("B".to_string(), Val::Bool(false)));
}

#[test]
fn crypto_roundtrip_fails_outside_the_alphabet_and_bad_inverse_is_shrunk() {
    let spec = dialect("crypto").unwrap().parse(CRYPTO).unwrap();
    assert_eq!(verdict_of(&spec, "roundtrip_letters"), Verdict::Holds);
    match verdict_of(&spec, "roundtrip_all") {
        Verdict::Fails { minimal, .. } => {
            assert_eq!(minimal, vec![("m".into(), Val::Nat(26)), ("k".into(), Val::Nat(0))]);
        }
        other => panic!("expected failure, got {other:?}"),
    }
    match verdict_of(&spec, "bad_inverse") {
        Verdict::Fails { minimal, .. } => {
            assert_eq!(minimal, vec![("m".into(), Val::Nat(0)), ("k".into(), Val::Nat(1))]);
        }
        other => panic!("expected failure, got {other:?}"),
    }
}

#[test]
fn undeclared_names_are_rejected_at_their_line() {
    let e = dialect("econ")
        .unwrap()
        .parse("var a : nat\nproperty p : a + zz > 0")
        .unwrap_err();
    assert_eq!(e.line, 2);
}
