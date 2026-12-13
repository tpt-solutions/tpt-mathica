//! Counterexample engine: bounded exhaustive search, property-based search,
//! repair suggestions, and the stress-test engine (boundary-biased,
//! multi-variable search, shrinking, and rule analysis).

pub mod eval;
pub mod proptest;
pub mod repair;
pub mod search;
pub mod stress;

pub use eval::{eval, Env, EvalError, Val};
pub use proptest::proptest_search;
pub use repair::suggest_repairs;
pub use search::{explain, search, DomValue, SearchOutcome};
pub use stress::{
    analyze_rules, domain, enumerate, literals, shrink, stress_claim, stress_forall, Assignment, RuleFinding, RuleSpec, StressOpts, StressReport,
    Verdict, VarTy,
};
