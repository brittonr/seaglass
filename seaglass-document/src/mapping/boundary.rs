//! Mapping-family domain boundary helpers.
//!
//! These helpers keep mapping-owned domain facts, validation, and mutation
//! plans separate from Automerge lifecycle mechanics. Storage adapters consume
//! these facts after the public document shell has materialized current state.

include!("boundary/first.rs");
include!("boundary/second.rs");
