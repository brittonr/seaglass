#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(unknown_lints)]
//! Tests for MappingSchemaDocument — round-trips, mutations, merge, persistence.

include!("mappingdocumenttests/first.rs");
include!("mappingdocumenttests/second.rs");
include!("mappingdocumenttests/third.rs");
include!("mappingdocumenttests/fourth.rs");
