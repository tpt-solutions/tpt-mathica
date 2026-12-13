//! Lean 4 ↔ TPT Mathica interop (spec §12 Phase 8 / TODO Phase 10).
//!
//! Two capabilities:
//!
//! 1. **Export/import format for selected Mathlib lemmas** (`format`): a
//!    versioned JSON schema plus an on-disk `Library` of imported lemmas. Each
//!    imported lemma records how far the *trusted* Rust kernel got in checking
//!    it.
//!
//! 2. **Lean as an external oracle** (`oracle`): Lean is invoked as a
//!    subprocess to suggest proofs. Per the trust boundary (spec §6), a Lean
//!    proof is *never* accepted by our system until the trusted kernel verifies
//!    it, so every oracle suggestion is marked `kernel_checked = false`.
//!
//! A best-effort translator (`translate`) turns a Lean statement into the TPT
//! Mathica surface `Exp` so the trusted kernel (in the CLI) can at least check
//! that the statement is a well-formed proposition.

pub mod format;
pub mod oracle;
pub mod translate;

pub use format::{ImportedLemma, LeanLemma, LeanLemmaSet, Library, VerificationStatus};
pub use oracle::{LeanOracle, OracleOutcome, OracleSuggestion};
pub use translate::{lean_to_exp, LeanTranslateError};

/// Translate a Lean statement to a surface `Exp`, if the supported subset
/// (quantifiers, implication, equality, arithmetic, connectives) is used.
pub fn try_surface(stmt: &str) -> Option<tpt_mathica_parser::ast::Exp> {
    lean_to_exp(stmt).ok()
}
