#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(clippy::module_name_repetitions)]
//! Pure constants for the Seaglass data transformation pipeline.
//!
//! All constant data is generated from Nickel source-of-truth files in
//! `seaglass-config-nickel/src/configs/*.ncl`. The generated Rust lives in
//! `src/generated/`. Hand-written utility functions (hex_to_rgba, etc.)
//! live alongside as thin wrappers.
//!
//! Re-generate with: `cargo run --bin seaglass-codegen`

pub mod generated;

// Re-export generated modules under their original names
pub mod colors;
pub mod config_constants {
    pub use super::generated::config_constants::*;
}
pub mod data_constants {
    pub use super::generated::data_constants::*;
}
pub mod dimensions;
pub mod error_messages {
    pub use super::generated::error_messages::*;
}
pub mod keybindings {
    pub use super::generated::keybindings::*;
}
pub mod regex_patterns {
    pub use super::generated::regex_patterns::*;
}
pub mod spacing;
pub mod ui_constants {
    pub use super::generated::ui_constants::*;
}

// Re-export commonly used constants
pub use config_constants::*;
pub use data_constants::*;
pub use dimensions::*;
pub use error_messages::*;
pub use ui_constants::*;

// Re-export color constants except css_vars to avoid conflicts
pub use colors::*;

// Re-export spacing constants and keep the legacy `space::*` module path.
pub use spacing::{font_size, margin, padding, radius, z_index};

pub mod space {
    pub use super::spacing::spacing::*;
}

// Convenience module for CSS variables from both colors and spacing
pub mod css_variables {
    pub mod colors {
        pub use super::super::colors::css_vars::*;
    }

    pub mod spacing {
        pub use super::super::spacing::css_vars::*;
    }
}
