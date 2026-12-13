//! Tactic layer for constructing kernel proofs interactively or via automation
//! (spec §14).
//!
//! Proofs are built in a name-based representation ([`named::Named`]) that is
//! only converted to trusted-kernel de Bruijn terms at the very end, where the
//! kernel's `check` certifies the result. The [`ProofState`] tracks open goals
//! and metavariable holes; the [`Tactic`] trait supplies the standard tactics
//! `intro`, `exact`, `apply`, `assumption`, `rewrite`, `induction`, `cases`,
//! and `split`.

pub mod named;
pub mod state;

pub use named::Named;
pub use state::{Assumption, Apply, Cases, Exact, Goal, Induction, Intro, ProofState, Rewrite, Split, Tactic, TacticResult};
