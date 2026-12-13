//! Numeric bridge: connects a Lean-style executable specification to real
//! code, and reports where the two disagree.
//!
//! The spec is a set of single-line `def`s over `Nat`, read by the Lean
//! translator in `lean_interop` (for example `def net (qty : Nat) (price : Nat)
//! : Nat := price * qty - price * qty / 10`). Specs are evaluated with the
//! native evaluator, which is untrusted and width-limited. The implementation is
//! an [`Executable`], either an in-process closure or an external command.
//!
//! The differential test enumerates boundary-biased inputs with the stress
//! engine's generators, compares the two results, and shrinks any mismatch to a
//! minimal input. Inputs where the spec overflows the configured width are
//! skipped and counted, because the spec's arithmetic is not defined there.

pub mod diff;
pub mod exec;
pub mod spec;

pub use diff::{differential, BridgeOpts, BridgeReport, BridgeVerdict};
pub use exec::{ClosureExec, CommandExec, ExecError, Executable};
pub use spec::{parse_defs, SpecFn};
pub use exec::parse_output;
