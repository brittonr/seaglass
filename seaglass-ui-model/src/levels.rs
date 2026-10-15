//! Compatibility severity export for UI callers.
//!
//! Canonical validation severity vocabulary lives in `seaglass-kernel`.
//! UI/display code owns presentation mapping for these domain values.

pub use seaglass_kernel::validation::Severity;
