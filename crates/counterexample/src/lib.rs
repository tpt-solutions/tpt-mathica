//! Counterexample engine: bounded exhaustive search and repair suggestions.

pub mod repair;
pub mod search;

pub use repair::suggest_repairs;
pub use search::{search, SearchOutcome};
