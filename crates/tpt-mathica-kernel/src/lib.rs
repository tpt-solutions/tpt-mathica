pub mod context;
pub mod equality;
pub mod error;
pub mod level;
pub mod normalize;
pub mod prim;
pub mod provenance;
pub mod term;
pub mod typecheck;

pub use context::Context;
pub use provenance::Provenance;
pub use error::KernelError;
pub use level::Level;
pub use term::{Prim, RcTerm, Term};

/// Infer the type of a term in a context.
pub use typecheck::infer;
/// Check that a term has a given type.
pub use typecheck::check;
