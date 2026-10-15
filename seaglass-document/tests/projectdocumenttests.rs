#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(unknown_lints)]
//! Tests for ProjectDocument — graph mutations, pipeline sync, persistence.

include!("projectdocumenttests/first.rs");
include!("projectdocumenttests/second.rs");
include!("projectdocumenttests/third.rs");
include!("projectdocumenttests/fourth.rs");
include!("projectdocumenttests/fifth.rs");
include!("projectdocumenttests/sixth.rs");
include!("projectdocumenttests/seventh.rs");
include!("projectdocumenttests/eighth.rs");
include!("projectdocumenttests/ninth.rs");
include!("projectdocumenttests/tenth.rs");
include!("projectdocumenttests/eleventh.rs");
