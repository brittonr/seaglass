#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

//! Local DuckDB source/sink provider adapter.

use seaglass_transform_registry::*;

include!("provider.rs");
include!("provider/sink.rs");
include!("errors.rs");
include!("execution.rs");
include!("execution/sink.rs");
include!("contract.rs");
include!("validation.rs");
include!("traits.rs");
include!("tests.rs");
