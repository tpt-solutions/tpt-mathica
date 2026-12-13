//! A suggested assumption must leave some case in the domain. Otherwise it is
//! vacuous: `n > 8` at bound 8 rules out every case, so no countermodel remains.

use tpt_mathica_challenge::{parse_challenge, run, Verdict};

#[test]
fn false_equation_gets_no_vacuous_assumption() {
    // No assumption makes `n + 0 = n + 1` true, so the verdict must be DISPROVED.
    let ch = parse_challenge("variables:\n  n : nat\n\nclaim:\n  n + 0 = n + 1\n").unwrap();
    let report = run(&ch, 8);
    assert!(
        matches!(report.verdict, Verdict::Disproved { .. }),
        "got {}",
        report.verdict
    );
}

#[test]
fn a_real_repair_is_still_offered() {
    // `n * n > n` fails only at n = 0 and n = 1, so `n > 1` is a genuine repair.
    let ch = parse_challenge("variables:\n  n : nat\n\nclaim:\n  n * n > n\n").unwrap();
    let report = run(&ch, 8);
    assert!(
        matches!(report.verdict, Verdict::MissingAssumption { .. }),
        "got {}",
        report.verdict
    );
}
