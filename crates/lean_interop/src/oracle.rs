//! Use Lean as an external oracle for proof suggestions (TODO Phase 10, item 2).
//!
//! Lean is invoked as a subprocess on a generated `.lean` file. Its result is a
//! *suggestion*, never a certified theorem. The trust boundary (spec §6) is
//! enforced by always returning `kernel_checked = false`: the lemma is only
//! accepted once the trusted Rust kernel verifies it.

use std::io::Write;
use std::process::Command;

/// Default tactic battery used to try to close a goal in Lean.
///
/// Each tactic is wrapped in `try` so a failed tactic does not abort the file;
/// if the battery leaves goals open, `lean` reports a compile error and we
/// treat the attempt as `Failed`.
pub const DEFAULT_TACTICS: &str = "\
  try decide
  try rfl
  try simp_all
  try aesop
  try omega
  try linarith
  try tauto
  try norm_num";

#[derive(Debug, Clone)]
pub struct LeanOracle {
    /// Path or name of the `lean` executable.
    pub lean_path: String,
}

impl Default for LeanOracle {
    fn default() -> Self {
        LeanOracle {
            lean_path: "lean".to_string(),
        }
    }
}

impl LeanOracle {
    pub fn new(lean_path: impl Into<String>) -> Self {
        LeanOracle {
            lean_path: lean_path.into(),
        }
    }

    /// Ask Lean to suggest a proof for `statement`. The result is untrusted
    /// (`kernel_checked` is always `false`).
    pub fn suggest(&self, statement: &str) -> OracleSuggestion {
        let file = match self.write_lean_file(statement) {
            Ok(f) => f,
            Err(_) => {
                return OracleSuggestion {
                    statement: statement.to_string(),
                    kernel_checked: false,
                    outcome: OracleOutcome::Unavailable,
                }
            }
        };
        let outcome = match self.run_lean(&file) {
            Ok(true) => OracleOutcome::Proved {
                tactics: DEFAULT_TACTICS.to_string(),
            },
            Ok(false) => OracleOutcome::Failed,
            Err(_) => OracleOutcome::Unavailable,
        };
        let _ = std::fs::remove_file(&file);
        OracleSuggestion {
            statement: statement.to_string(),
            kernel_checked: false,
            outcome,
        }
    }

    fn write_lean_file(&self, statement: &str) -> std::io::Result<std::path::PathBuf> {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("tpt_lean_{}.lean", std::process::id()));
        let mut f = std::fs::File::create(&path)?;
        writeln!(f, "import Mathlib")?;
        writeln!(f, "set_option maxHeartbeats 1000000")?;
        writeln!(f, "theorem __tpt_goal : {statement} := by")?;
        for line in DEFAULT_TACTICS.lines() {
            writeln!(f, "  {line}")?;
        }
        Ok(path)
    }

    /// Run `lean <file>` and return `Ok(true)` iff it exited successfully
    /// (i.e. the goal was fully closed), `Ok(false)` on a failed proof, and
    /// `Err` if the binary could not be launched.
    fn run_lean(&self, path: &std::path::Path) -> std::io::Result<bool> {
        let output = Command::new(&self.lean_path)
            .arg(path)
            .output()?;
        Ok(output.status.success())
    }
}

/// Outcome of asking Lean to prove a statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OracleOutcome {
    /// Lean closed the goal; `tactics` is the accepted script.
    Proved { tactics: String },
    /// Lean could not prove the statement (open goals or errors).
    Failed,
    /// The `lean` binary is not available on this machine.
    Unavailable,
}

/// A proof suggestion produced by the external Lean oracle.
///
/// `kernel_checked` is `false` by construction: per spec §6 the suggestion is
/// untrusted until the trusted Rust kernel verifies it.
#[derive(Debug, Clone)]
pub struct OracleSuggestion {
    pub statement: String,
    pub kernel_checked: bool,
    pub outcome: OracleOutcome,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_when_lean_missing() {
        let oracle = LeanOracle::new("this-binary-should-not-exist-xyz");
        let s = oracle.suggest("∀ n : Nat, n + 0 = n");
        assert!(!s.kernel_checked, "suggestions must never be kernel-checked");
        assert_eq!(s.outcome, OracleOutcome::Unavailable);
    }
}
