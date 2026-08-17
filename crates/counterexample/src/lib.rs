//! Counterexample engine: bounded exhaustive search, property-based search,
//! and repair suggestions.

pub mod proptest;
pub mod repair;
pub mod search;

pub use proptest::proptest_search;
pub use repair::suggest_repairs;
pub use search::{explain, search, DomValue, SearchOutcome};
