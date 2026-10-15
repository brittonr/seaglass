//! Backend-neutral registry owner modules.
//!
//! `lib.rs` remains the compatibility facade for existing crate-root imports,
//! while focused owner modules hold deterministic core behavior.

pub mod provider;

/// Compatibility path for existing provider registry imports.
pub mod provider_registry {
    pub use super::provider::registry::*;
}
