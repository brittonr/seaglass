#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

// seaglass-web/src/lib.rs
// Web interface modules for Seaglass

pub mod adapters;
pub mod commands;
pub mod components;
pub mod config;
pub mod diagnostics;
pub mod flow;
pub mod hooks;
pub mod ids;
pub mod models;
pub mod platform;
pub mod services;
#[cfg(any(target_arch = "wasm32", test))]
pub mod navigation_owner {
    pub use crate::services::navigation_service::{
        external_window_features, is_allowed_external_url,
    };
}
pub mod theme;
pub mod time;
pub mod utils;

// Re-export commonly used items
// pub use components::app::app;
