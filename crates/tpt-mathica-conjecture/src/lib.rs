//! Conjecture engine (spec §7.7, §12, §13): mutation rules wired through the
//! counterexample / automation prove-disprove loop.
//!
//! A seed conjecture is strengthened into a battery of single-edit *mutants* (see
//! [`mutate`]) and each is classified by the same machinery the rest of the lab
//! uses:
//!
//! - the trusted, *sound* structural prover ([`tpt_mathica_automation::prove`]) certifies
//!   provable statements;
//! - the bounded counterexample engine ([`tpt_mathica_counterexample::search`]) falsifies
//!   false ones;
//! - everything else is reported `Unknown`.
//!
//! The result is a [`Report`] that the CLI renders to show which mutants survive
//! (provable), which are refuted (with their counterexamples), and which the lab
//! cannot decide within the search bound.

pub mod mutate;

use tpt_mathica_parser::ast::Exp;

pub use mutate::{mutate, Mutant, MutationRule};

use tpt_mathica_automation::prove as automation_prove;
use tpt_mathica_counterexample::search as cex_search;
use tpt_mathica_counterexample::{DomValue, SearchOutcome};
use tpt_mathica_elaborator::elaborate;
use tpt_mathica_kernel::term::RcTerm;

/// Verdict for a single candidate (mutant) conjecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Certified provable by the trusted structural prover.
    Proved,
    /// Falsified: a concrete counterexample was found within the search bound.
    Disproved(Vec<DomValue>),
    /// No counterexample up to the search bound, but no certified proof either.
    /// This is bounded evidence only, so it is not a proof.
    NoCounterexample { bound: u64 },
    /// Neither proven nor falsified within the available automation.
    Unknown,
}

impl Verdict {
    pub fn is_proved(&self) -> bool {
        matches!(self, Verdict::Proved)
    }
    pub fn is_disproved(&self) -> bool {
        matches!(self, Verdict::Disproved(_))
    }
}

/// A mutant together with its classification.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// The mutated surface expression.
    pub expr: Exp,
    /// Which rule produced it.
    pub rule: MutationRule,
    /// Human-readable explanation of the edit.
    pub description: String,
    /// How the lab classified this candidate.
    pub verdict: Verdict,
}

/// The outcome of running the conjecture engine over a seed.
#[derive(Debug, Clone)]
pub struct Report {
    /// The original seed conjecture.
    pub seed: Exp,
    /// Every candidate, including the original (rule `Original`).
    pub candidates: Vec<Candidate>,
}

impl Report {
    /// Candidates certified provable.
    pub fn proved(&self) -> impl Iterator<Item = &Candidate> {
        self.candidates.iter().filter(|c| c.verdict.is_proved())
    }
    /// Candidates falsified by a counterexample.
    pub fn disproved(&self) -> impl Iterator<Item = &Candidate> {
        self.candidates.iter().filter(|c| c.verdict.is_disproved())
    }
    /// Candidates the lab could not decide.
    pub fn unknown(&self) -> impl Iterator<Item = &Candidate> {
        self.candidates
            .iter()
            .filter(|c| matches!(c.verdict, Verdict::Unknown))
    }
}

/// Run the conjecture engine over `seed`: generate the original and all single-edit
/// mutants, then classify each through the prove/disprove loop with the given
/// `Nat`/`Bool` search `bound`.
pub fn run(seed: &Exp, bound: u64) -> Report {
    let mut candidates = Vec::new();
    let original = Mutant {
        expr: seed.clone(),
        rule: MutationRule::Original,
        description: "original seed conjecture".to_string(),
    };
    candidates.push(classify(&original, bound));
    for m in mutate(seed) {
        // A mutant that is a bare arithmetic term (`(n * 1)`) states no claim,
        // so it is not a conjecture and is not classified or recorded.
        if is_proposition(&m.expr) {
            candidates.push(classify(&m, bound));
        }
    }
    Report {
        seed: seed.clone(),
        candidates,
    }
}

/// Whether an expression states a claim. Relations, logical connectives,
/// quantifiers and the Boolean constants do. Numerals and arithmetic do not.
/// Variables and applications are kept: they may be Boolean-valued, and if they
/// are not, elaboration rejects them and they are reported `Unknown`.
pub fn is_proposition(e: &Exp) -> bool {
    use tpt_mathica_parser::ast::BinOp;
    match e {
        Exp::Bin(op, _, _) => matches!(
            op,
            BinOp::Eq | BinOp::Gt | BinOp::Ge | BinOp::Lt | BinOp::Le
        ),
        Exp::Num(_) | Exp::Type | Exp::Nat | Exp::Bool | Exp::Fin(_) | Exp::Fun(..) => false,
        _ => true,
    }
}

/// Classify one mutant: try the sound prover first, then the counterexample
/// engine, otherwise report `Unknown`.
fn classify(m: &Mutant, bound: u64) -> Candidate {
    let term: RcTerm = match elaborate(&m.expr) {
        Ok(t) => t,
        Err(_) => {
            return Candidate {
                expr: m.expr.clone(),
                rule: m.rule,
                description: m.description.clone(),
                verdict: Verdict::Unknown,
            };
        }
    };

    if automation_prove(&term).is_proved() {
        return Candidate {
            expr: m.expr.clone(),
            rule: m.rule,
            description: m.description.clone(),
            verdict: Verdict::Proved,
        };
    }

    match cex_search(&term, bound) {
        SearchOutcome::Counterexample(vals) => Candidate {
            expr: m.expr.clone(),
            rule: m.rule,
            description: m.description.clone(),
            verdict: Verdict::Disproved(vals),
        },
        SearchOutcome::Unsupported => Candidate {
            expr: m.expr.clone(),
            rule: m.rule,
            description: m.description.clone(),
            verdict: Verdict::Unknown,
        },
        SearchOutcome::Exhausted => {
            // No counterexample up to `bound` and not certified: bounded evidence
            // only, since a bounded search cannot prove a universal statement.
            Candidate {
                expr: m.expr.clone(),
                rule: m.rule,
                description: m.description.clone(),
                verdict: Verdict::NoCounterexample { bound },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_mathica_parser::parse_expr;

    #[test]
    fn arithmetic_mutants_are_not_candidates() {
        // `n * 1` is a mutant of the seed's right side, but it is a term, not a claim.
        let seed = parse_expr("forall n : nat, n * 1 = n").unwrap();
        let report = run(&seed, 20);
        assert!(report.candidates.len() > 1, "expected some mutants");
        for c in &report.candidates {
            assert!(is_proposition(&c.expr), "not a proposition: {}", c.expr);
        }
    }

    #[test]
    fn proposition_shapes() {
        for src in ["n = m", "n < 3", "true", "not (n = m)", "forall n : nat, n = n"] {
            assert!(is_proposition(&parse_expr(src).unwrap()), "{src}");
        }
        for src in ["n * 1", "n + 0", "3"] {
            assert!(!is_proposition(&parse_expr(src).unwrap()), "{src}");
        }
    }

    #[test]
    fn classifies_seed_with_counterexample() {
        // Original is false; engine should surface at least the disproved
        // original and leave the rest unknown/provable.
        let seed = parse_expr("forall n : nat, n > 0 -> n * n > n").unwrap();
        let report = run(&seed, 50);
        let orig = report
            .candidates
            .iter()
            .find(|c| c.rule == MutationRule::Original)
            .expect("original present");
        assert!(orig.verdict.is_disproved(), "seed should be disproved: {orig:?}");
    }

    #[test]
    fn true_seed_is_proved() {
        let seed = parse_expr("forall n : nat, n >= n").unwrap();
        let report = run(&seed, 50);
        let orig = report
            .candidates
            .iter()
            .find(|c| c.rule == MutationRule::Original)
            .expect("original present");
        assert!(orig.verdict.is_proved(), "seed should be proved: {orig:?}");
    }
}
