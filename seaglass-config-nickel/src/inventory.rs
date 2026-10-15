//! Schema-backed generated Nickel contract catalog.
//!
//! This module records the selected first slice of generated contract families
//! and renders a deterministic `main.ncl`-style index. The initial slice uses
//! Rust/Serde DTO schemas because they already have checked-in generated Nickel
//! contracts plus positive and negative fixture rails.

include!("inventory/first.rs");
include!("inventory/second.rs");
