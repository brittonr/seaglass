#![allow(clippy::module_name_repetitions)]
#![allow(unknown_lints)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Seaglass daemon — pipeline processing over iroh P2P QUIC.
//!
//! This crate provides the daemon binary and its route handlers.
//! Re-exports for integration testing.

pub mod agent_rpc;
pub mod agent_rpc_client;
pub mod collab;
pub mod errors;
pub mod mcp_bridge;
pub mod pipeline_source;
pub mod ports;
pub mod routes;
pub mod state;
pub mod workbench;
