//! Language server (spec 9.3): diagnostics, hover, goal-state display, and
//! proof-repair suggestions after definition changes.

pub mod analysis;
pub mod repair;
pub mod server;
pub mod util;

pub use analysis::{analyze, Analysis, DeclInfo, Diag, Severity};
pub use repair::{repair, RepairSuggestion};
pub use server::{run_stdio, Backend};
pub use util::{decl_range_for, full_range, offset_to_position, position_in_range, position_to_offset};
