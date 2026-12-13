//! Property-based counterexample search via `proptest` (spec §7.6, method 1).
//!
//! Rather than enumerating every value up to a bound, we draw random values
//! from a domain and check whether the instantiated proposition is false. This
//! is effective at surfacing small, "obvious" counterexamples quickly.
//!
//! The current implementation supports a single leading `Nat` binder; the
//! exhaustive engine's `domain_values` can be extended later for richer domains
//! (the `Fin`/`Bool` desugaring already routes through `Nat`).

use tpt_mathica_kernel::normalize::{denote, normalize, subst};
use tpt_mathica_kernel::term::RcTerm;
use tpt_mathica_kernel::term::Term;

use proptest::test_runner::{Config, RngSeed, TestCaseError, TestRunner};

use crate::search::{DomValue, SearchOutcome};
/// Largest `Nat` value the random search will sample. Numerals are unary
/// `Succ` chains; the test and worker threads get a larger stack through
/// `.cargo/config.toml` (`RUST_MIN_STACK`), so this stays at the exhaustive
/// search bound.
const MAX_SAMPLE: u64 = 100;

/// Search `term` for a counterexample by randomized property testing.
///
/// `cases` is the number of random inputs to try; `seed` makes the run
/// reproducible. Returns a `Counterexample` holding the falsifying `Nat` if one
/// is found, `Exhausted` if none appear within `cases`, or `Unsupported` when
/// the term is not a `Pi` over `Nat`.
pub fn proptest_search(term: &RcTerm, cases: u32, seed: Option<u64>) -> SearchOutcome {
    let (dom, body) = match term.as_ref() {
        Term::Pi { dom, body } => (dom, body),
        _ => return SearchOutcome::Unsupported,
    };
    if !matches!(dom.as_ref(), Term::Nat) {
        return SearchOutcome::Unsupported;
    }

    let body = body.clone();
    // Do not write regression files during counterexample search.
    let mut config = Config {
        cases: cases.max(1),
        failure_persistence: None,
        ..Default::default()
    };
    if let Some(s) = seed {
        config.rng_seed = RngSeed::Fixed(s);
    }

    let mut runner = TestRunner::new(config);
    // Numerals are unary `Succ` chains (`Term::nat`), so sampling an unbounded
    // u64 would try to build billions of nodes. Keep samples small.
    let strategy = 0u64..=MAX_SAMPLE;
    let result = runner.run(&strategy, |n| {
        let inst = subst(&body, &Term::nat(n), 0);
        let prop = normalize(&inst);
        match denote(&prop) {
            Some(true) => Ok(()),
            Some(false) => Err(TestCaseError::fail(format!("counterexample {n}"))),
            None => Ok(()),
        }
    });

    match result {
        Ok(()) => SearchOutcome::Exhausted,
        Err(e) => {
            let s = format!("{e}");
            if let Some(n) = s.split_whitespace().find_map(|w| w.parse::<u64>().ok()) {
                SearchOutcome::Counterexample(vec![DomValue::Nat(n)])
            } else {
                SearchOutcome::Exhausted
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::proptest_search;
    use crate::search::{DomValue, SearchOutcome};
    use tpt_mathica_elaborator::elaborate;
    use tpt_mathica_parser::parse_expr;

    #[test]
    fn proptest_finds_counterexample() {
        // forall n : nat, n > 0 -> n * n > n   fails at n = 1
        let e = parse_expr("forall n : nat, n > 0 -> n * n > n").unwrap();
        let t = elaborate(&e).unwrap();
        match proptest_search(&t, 1024, Some(1)) {
            SearchOutcome::Counterexample(v) => {
                assert!(matches!(v[0], DomValue::Nat(1)));
            }
            other => panic!("expected counterexample, got {other:?}"),
        }
    }
}
