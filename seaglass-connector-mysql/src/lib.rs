#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

//! MySQL/MariaDB source/sink provider adapter.
//!
//! The provider mirrors the Postgres connector's authority shape: host-approved
//! endpoint, database, table or query hash, `credential_ref`, and TLS mode,
//! all checked before the client seam opens a connection. Reads map MySQL
//! column types strictly into a bounded Parquet payload; writes commit rows in
//! one InnoDB transaction and refuse non-transactional tables.

use seaglass_transform_registry::*;

include!("contract.rs");
include!("model.rs");
include!("policy.rs");
include!("plan.rs");
include!("provider.rs");
include!("mapping.rs");
include!("convert.rs");
include!("source.rs");
include!("sinkrows.rs");
include!("sinkplan.rs");
include!("receipt.rs");
include!("connection.rs");
include!("adaptervalue.rs");
include!("adapter.rs");
include!("traits.rs");
include!("tests.rs");
