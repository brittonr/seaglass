#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(clippy::module_name_repetitions)]

//! Durable pipeline file serialization and deserialization.
//!
//! This crate owns `.ncl`, `.json`, and `.sg` pipeline definitions. Raw data
//! readers and writers live in `seaglass-data-io`.

#[cfg(feature = "document-codec")]
pub mod binary;
#[cfg(feature = "nickel-codec")]
pub mod configuration;
pub mod interchange;
pub mod service;

/// Compatibility path for the historical Automerge codec module.
#[cfg(feature = "document-codec")]
pub mod document_codec {
    pub use crate::binary::*;
}

/// Compatibility path for the historical Nickel codec module.
#[cfg(feature = "nickel-codec")]
pub mod nickel_codec {
    pub use crate::configuration::*;
}

/// Compatibility path for historical pipeline format imports.
pub mod pipeline_format {
    pub use crate::interchange::*;
}

/// Compatibility path for historical pipeline I/O service imports.
pub mod pipeline_io_service {
    pub use crate::service::*;
}

/// Format dispatch owner module for pipeline file detection and conversion.
pub mod format_dispatch {
    pub use crate::interchange::*;
}

/// Codec owner module for concrete durable pipeline codecs.
pub mod codecs {
    #[cfg(feature = "document-codec")]
    pub use crate::binary::*;
    #[cfg(feature = "nickel-codec")]
    pub use crate::configuration::*;
}
