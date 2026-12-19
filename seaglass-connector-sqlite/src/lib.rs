#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

//! Local SQLite source/sink provider adapter.
//!
//! The provider follows the local DuckDB shape: host-approved provider root,
//! explicit source/sink capabilities, bounded Parquet data-plane payloads, and
//! hash-only receipts. Every policy check runs before SQLite opens or creates
//! a database file.

use seaglass_transform_registry::*;

include!("contract.rs");
include!("provider.rs");
include!("policy.rs");
include!("writemode.rs");
include!("query.rs");
include!("tableinfo.rs");
include!("mapping.rs");
include!("columnmap.rs");
include!("source.rs");
include!("sink.rs");
include!("writer.rs");
include!("receipt.rs");
include!("traits.rs");
include!("tests.rs");
