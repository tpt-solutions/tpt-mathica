//! Export/import format for selected Mathlib lemmas (TODO Phase 10, item 1).
//!
//! We define a small versioned JSON schema so that a curated set of Lean/ Mathlib
//! lemmas can be exchanged with TPT Mathica, plus an on-disk `Library` that
//! records what the trusted kernel managed to verify about each lemma.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// A single theorem/lemma exported from Lean (e.g. from Mathlib).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LeanLemma {
    /// Fully-qualified Lean declaration name, e.g. `Nat.add_zero`.
    pub name: String,
    /// The statement as Lean surface syntax, e.g. `∀ n, n + 0 = n`.
    pub statement: String,
    /// Declaration kind: `theorem`, `lemma`, `def`, ...
    #[serde(default = "default_kind")]
    pub kind: String,
    /// Originating Lean file, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_file: Option<String>,
    /// Lean version that produced the export, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lean_version: Option<String>,
}

fn default_kind() -> String {
    "theorem".to_string()
}

/// A versioned collection of exported Lean lemmas.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeanLemmaSet {
    /// Interchange format version.
    pub format: String,
    /// Mathlib / Lean toolchain tag, optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toolchain: Option<String>,
    pub lemmas: Vec<LeanLemma>,
}

impl LeanLemmaSet {
    pub fn new(lemmas: Vec<LeanLemma>) -> Self {
        LeanLemmaSet {
            format: "tpt-mathica-lean/1".to_string(),
            toolchain: None,
            lemmas,
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        // Lean exports written on Windows often start with a UTF-8 byte-order mark,
        // which serde_json rejects.
        serde_json::from_str(s.trim_start_matches('\u{feff}'))
    }

    pub fn from_json_file(path: &Path) -> std::io::Result<LeanLemmaSet> {
        let s = std::fs::read_to_string(path)?;
        Self::from_json(&s)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }
}

/// How far the trusted kernel verified an imported lemma.
///
/// This is the heart of the trust boundary (spec §6): a Lean proof is *untrusted*
/// until the kernel replays it, so we never silently mark a lemma as accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerificationStatus {
    /// The kernel elaborated the statement to a proposition (`Sort`).
    /// The statement is well-formed in our theory, but no proof is certified.
    StatementChecked,
    /// The kernel could not parse/elaborate the statement; stored raw only.
    RawOnly,
    /// An external Lean proof was supplied, but the trusted kernel has NOT
    /// replayed/verified it. The lemma is NOT accepted in this state.
    UnverifiedExternalProof,
}

/// A lemma imported from Lean and stored in the local `Library`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedLemma {
    pub name: String,
    pub lean_statement: String,
    /// Best-effort translation to TPT Mathica surface syntax, if parseable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_file: Option<String>,
    pub status: VerificationStatus,
    /// Present only when the trusted kernel has verified an actual proof.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kernel_proof: Option<String>,
    /// Optional human-readable note (e.g. why a kernel check was skipped).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl ImportedLemma {
    pub fn from_lean_lemma(lemma: &LeanLemma, surface: Option<String>, status: VerificationStatus) -> Self {
        ImportedLemma {
            name: lemma.name.clone(),
            lean_statement: lemma.statement.clone(),
            surface,
            kind: lemma.kind.clone(),
            source_file: lemma.source_file.clone(),
            status,
            kernel_proof: None,
            note: None,
        }
    }
}

/// On-disk store of imported Lean lemmas (JSON).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Library {
    pub lemmas: Vec<ImportedLemma>,
}

impl Library {
    pub fn load(path: &Path) -> std::io::Result<Library> {
        match std::fs::read_to_string(path) {
            Ok(s) => serde_json::from_str(&s)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Library::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let s = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(path, s)
    }

    /// Insert or replace a lemma by name.
    pub fn insert(&mut self, lemma: ImportedLemma) {
        if let Some(existing) = self.lemmas.iter_mut().find(|x| x.name == lemma.name) {
            *existing = lemma;
        } else {
            self.lemmas.push(lemma);
        }
    }

    pub fn by_name(&self, name: &str) -> Option<&ImportedLemma> {
        self.lemmas.iter().find(|x| x.name == name)
    }

    pub fn verified_count(&self) -> usize {
        self.lemmas
            .iter()
            .filter(|l| matches!(l.status, VerificationStatus::StatementChecked))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lemma_set_json_roundtrip() {
        let set = LeanLemmaSet::new(vec![LeanLemma {
            name: "Nat.add_zero".into(),
            statement: "∀ n : Nat, n + 0 = n".into(),
            kind: "theorem".into(),
            source_file: None,
            lean_version: Some("4.0".into()),
        }]);
        let json = set.to_json().unwrap();
        let back = LeanLemmaSet::from_json(&json).unwrap();
        assert_eq!(back.lemmas.len(), 1);
        assert_eq!(back.lemmas[0].name, "Nat.add_zero");
        assert_eq!(back.format, "tpt-mathica-lean/1");
    }

    #[test]
    fn library_save_load() {
        let mut lib = Library::default();
        lib.insert(ImportedLemma {
            name: "Nat.add_zero".into(),
            lean_statement: "∀ n : Nat, n + 0 = n".into(),
            surface: Some("forall n : nat, ((n + 0) = n)".into()),
            kind: "theorem".into(),
            source_file: None,
            status: VerificationStatus::RawOnly,
            kernel_proof: None,
            note: None,
        });
        let path = std::env::temp_dir().join("tpt_lean_lib_test.json");
        lib.save(&path).unwrap();
        let loaded = Library::load(&path).unwrap();
        assert_eq!(loaded.lemmas.len(), 1);
        assert_eq!(loaded.lemmas[0].name, "Nat.add_zero");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn import_from_lean_json_translates() {
        let json = json!({
            "format": "tpt-mathica-lean/1",
            "lemmas": [{ "name": "Nat.add_zero", "statement": "∀ n : Nat, n + 0 = n" }]
        })
        .to_string();
        let set = LeanLemmaSet::from_json(&json).unwrap();
        assert_eq!(set.lemmas[0].name, "Nat.add_zero");
        // The arithmetic subset translates to our surface `Exp`.
        assert!(crate::try_surface(&set.lemmas[0].statement).is_some());
    }
}
