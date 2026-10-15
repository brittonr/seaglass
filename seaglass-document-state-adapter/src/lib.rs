#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Automerge-backed adapter for application state and document undo ports.

mod adapter;
mod failure;
mod policy;

pub use adapter::DocumentStateAccess;
pub use failure::DocumentStateAccessError;
pub use policy::{DocumentUndoBudget, DEFAULT_MAX_DOCUMENT_UNDO_STACK_BYTES};
