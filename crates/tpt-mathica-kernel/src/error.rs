use std::fmt;

/// Errors produced by the trusted kernel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KernelError {
    UnboundVariable(u32),
    NotAFunction,
    DomainMismatch {
        expected: String,
        found: String,
    },
    ExpectedSort(String),
    InvalidSucc,
    InvalidRefl,
    EqualityTypeMismatch,
    UnknownPrimitive,
    NotImplemented(String),
}

impl fmt::Display for KernelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KernelError::UnboundVariable(i) => write!(f, "unbound variable (de Bruijn index {i})"),
            KernelError::NotAFunction => write!(f, "term is not a function"),
            KernelError::DomainMismatch { expected, found } => {
                write!(f, "domain mismatch: expected {expected}, found {found}")
            }
            KernelError::ExpectedSort(t) => write!(f, "expected a sort, found {t}"),
            KernelError::InvalidSucc => write!(f, "succ applied to a non-Nat term"),
            KernelError::InvalidRefl => write!(f, "malformed reflexivity proof"),
            KernelError::EqualityTypeMismatch => {
                write!(f, "equality arguments do not have the equality type")
            }
            KernelError::UnknownPrimitive => write!(f, "unknown primitive constant"),
            KernelError::NotImplemented(s) => write!(f, "not implemented: {s}"),
        }
    }
}

impl std::error::Error for KernelError {}
