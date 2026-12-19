//! HTTP route handlers for the daemon API.

pub mod collab;
pub mod health;
pub mod pipeline;
pub mod ports;
pub mod process;
pub(crate) mod process_core;
pub(crate) mod process_data_plane;
pub(crate) mod process_runtime;
pub mod workbench;
