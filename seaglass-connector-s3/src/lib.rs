#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

//! S3-compatible object-store source/sink provider adapter.

#[cfg(feature = "object-store-s3-adapter")]
use futures::{StreamExt, TryStreamExt};
#[cfg(feature = "object-store-s3-adapter")]
use object_store::ObjectStoreExt;

use seaglass_transform_registry::*;

include!("policy.rs");
include!("credentials.rs");
include!("client.rs");
include!("clientio.rs");
include!("shared.rs");
include!("provider.rs");
include!("targets.rs");
include!("metadata.rs");
include!("fields.rs");
include!("validation.rs");
include!("receipt.rs");
include!("inventory.rs");
include!("tabular.rs");
include!("incremental.rs");
include!("sink.rs");
include!("target.rs");
include!("inventorytarget.rs");
include!("incrementaltarget.rs");

impl<C> S3ObjectStoreIoProvider<C>
where
    C: S3ObjectStoreClient,
{
    s3_inventory_methods!();
    s3_incremental_methods!();
    s3_sink_methods!();
    s3_target_methods!();
    s3_inventory_target_methods!();
    s3_incremental_target_methods!();
}

include!("traits.rs");
include!("tests.rs");
