//! Compatibility re-export for the Steel runtime adapter.
//!
//! New runtime code should use [`super::steel_runtime_adapter`]. This module is
//! retained so existing imports from `runtime::steel_mapping` keep compiling
//! while the Steel-specific mapping, identity, materialization, and evaluator
//! shell boundary is owned by the explicit adapter module.

pub use super::steel_runtime_adapter::*;
