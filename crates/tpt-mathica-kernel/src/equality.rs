//! Definitional equality (spec §11).
//!
//! `def_eq` is implemented in [`crate::normalize`]; this module re-exports it so
//! that callers and tests can refer to `tpt_mathica_kernel::equality::def_eq`.

pub use crate::normalize::def_eq;
