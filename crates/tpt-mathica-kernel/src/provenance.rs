//! How a result was established. Every engine can say what its verdict rests
//! on, so output never presents a bounded or untrusted result as a proof.

use std::fmt;

/// The evidence behind a verdict, from strongest to weakest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    /// The trusted kernel checked a proof term.
    KernelChecked,
    /// The trusted structural prover certified a proof.
    StructuralProof,
    /// An external prover's proof was re-checked by the certificate checker.
    CertifiedExternal,
    /// An external prover answered, and its answer was not re-checked.
    UncertifiedExternal,
    /// No counterexample within `bound`. This is evidence, not a proof.
    BoundedSearch { bound: u64 },
    /// Checked on `count` sampled inputs. This is evidence, not a proof.
    SampledInputs { count: u64 },
    /// A counterexample from the native evaluator. Untrusted until the kernel
    /// confirms it.
    NativeEvaluation,
}

impl Provenance {
    /// Whether this provenance establishes the statement, rather than only
    /// evidence for it.
    pub fn is_proof(self) -> bool {
        matches!(
            self,
            Provenance::KernelChecked | Provenance::StructuralProof | Provenance::CertifiedExternal
        )
    }
}

impl fmt::Display for Provenance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Provenance::KernelChecked => write!(f, "kernel-checked"),
            Provenance::StructuralProof => write!(f, "certified by the structural prover"),
            Provenance::CertifiedExternal => write!(f, "certified external proof"),
            Provenance::UncertifiedExternal => write!(f, "external prover, not re-checked"),
            Provenance::BoundedSearch { bound } => {
                write!(f, "bounded search to {bound}, not a proof")
            }
            Provenance::SampledInputs { count } => {
                write!(f, "checked on {count} inputs, not a proof")
            }
            Provenance::NativeEvaluation => {
                write!(f, "native evaluation, untrusted until the kernel confirms it")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Provenance;

    #[test]
    fn only_proof_provenances_establish_a_statement() {
        assert!(Provenance::KernelChecked.is_proof());
        assert!(Provenance::StructuralProof.is_proof());
        assert!(Provenance::CertifiedExternal.is_proof());
        assert!(!Provenance::UncertifiedExternal.is_proof());
        assert!(!Provenance::BoundedSearch { bound: 10 }.is_proof());
        assert!(!Provenance::SampledInputs { count: 10 }.is_proof());
        assert!(!Provenance::NativeEvaluation.is_proof());
    }

    #[test]
    fn bounded_label_states_the_bound() {
        assert_eq!(
            Provenance::BoundedSearch { bound: 32 }.to_string(),
            "bounded search to 32, not a proof"
        );
    }
}
