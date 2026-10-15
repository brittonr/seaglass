#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

//! HTTP/webhook source/sink provider adapter.

use seaglass_transform_registry::*;

include!("model.rs");
include!("sharedsink.rs");
include!("contract.rs");
include!("client.rs");
include!("params.rs");
include!("metadata.rs");
include!("shape.rs");
include!("validation.rs");
include!("receipt.rs");
include!("composition.rs");
include!("source.rs");
include!("sink.rs");
include!("target.rs");
include!("responsevalidation.rs");

impl<C> HttpWebhookIoProvider<C>
where
    C: HttpWebhookClient,
{
    http_composition_methods!();
    http_source_methods!();
    http_sink_methods!();
    http_target_methods!();
    http_response_validation_methods!();
}

include!("traits.rs");
