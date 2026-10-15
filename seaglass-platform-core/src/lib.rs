#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        reason = "platform-core contracts and tests import concrete trait/fact types at API boundaries"
    )
)]
//! Product-agnostic platform contracts for Seaglass platform adapters.
//!
//! This crate owns only pure traits, error types, and portable metadata. Native,
//! browser, pipeline, data I/O, and Polars-backed adapter code lives in higher
//! crates.

#[path = "download/payload.rs"]
pub mod transfer;

pub mod diagnostics;
pub mod download {
    pub mod filename;

    pub mod payload {
        pub use crate::transfer::*;
    }
}
pub mod error;
mod guard;
pub mod storage_key {
    pub use crate::guard::validate_storage_key;
}
pub mod traits;

pub fn sanitize_download_filename(filename: &str) -> Result<String, PlatformError> {
    download::filename::sanitize(filename)
}
pub use error::PlatformError;
pub use guard::validate_storage_key;
pub use traits::{
    write_clipboard_text, ClipboardTextWriter, FileInfo, FileOperations, MemoryOperations,
    PlatformAdapter, PlatformStorageInfo, StorageInfo, StorageOperations, StorageWriteRequest,
};
