#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

//! Postgres source/sink provider adapter.

use seaglass_transform_registry::*;

include!("policy.rs");
include!("fieldvalidation.rs");
include!("model.rs");
include!("connection.rs");
include!("adapter.rs");
include!("adapterclient.rs");
include!("validation.rs");
include!("materialization.rs");
include!("statement.rs");
include!("copyload.rs");
include!("copyplan.rs");
include!("shared.rs");
include!("provider.rs");
include!("targets.rs");
include!("columnparse.rs");
include!("conflict.rs");
include!("cursorvalidation.rs");
include!("metadata.rs");
include!("receipt.rs");
include!("source.rs");
include!("discovery.rs");
include!("sink.rs");
include!("target.rs");
include!("readshape.rs");
include!("schemavalidation.rs");
include!("incrementalshape.rs");
include!("cursor.rs");
include!("cursorwindow.rs");
include!("writeshape.rs");

impl<C> PostgresIoProvider<C>
where
    C: PostgresClient,
{
    postgres_source_methods!();
    postgres_discovery_methods!();
    postgres_sink_methods!();
    postgres_target_methods!();
    postgres_read_shape_methods!();
    postgres_schema_validation_methods!();
    postgres_incremental_shape_methods!();
    postgres_cursor_methods!();
    postgres_write_shape_methods!();
}

include!("traits.rs");
include!("tests.rs");
