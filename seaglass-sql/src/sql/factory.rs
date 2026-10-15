//! Engine factory — creates SqlEngine instances.
//!
//! # FCIS: Imperative Shell (thin)
//!
//! Returns a `WasmEngine` instance that works on all targets.
//! Uses sqlparser + Polars lazy operations for full SQL execution.
//! No platform-specific dispatch needed — single implementation.

/// Create a SQL engine.
///
/// Returns a `WasmEngine` that works on all targets (native + WASM).
/// Uses sqlparser for parsing and Polars lazy operations for execution.
pub fn create() -> super::WasmRuntime {
    super::WasmRuntime::new()
}

/// Create a SQL engine with an explicit timestamp input.
pub fn create_at(now_utc: chrono::DateTime<chrono::Utc>) -> super::WasmRuntime {
    super::WasmRuntime::new_at(now_utc)
}
