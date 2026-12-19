#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::underscore_in_module_filename,
        tigerstyle::non_trait_imports,
        tigerstyle::path_segment_repetition,
        tigerstyle::excessive_file_length,
        reason = "data I/O Polars-backed adapters preserve format and record-domain compatibility names"
    )
)]

//! Data file readers, writers, format detection, validation, and path helpers.
//!
//! This crate intentionally excludes durable pipeline document serialization and
//! Nickel pipeline evaluation dependencies.

pub mod csv;
pub mod delimited;
pub mod directory {
    pub mod ops {
        pub use crate::fs::folders::*;
    }
}
pub mod errors;
pub mod spreadsheet;
pub mod workbook {
    pub use crate::spreadsheet::*;
}
pub mod excel {
    pub use crate::spreadsheet::*;
}
pub mod file {
    pub mod formats {
        pub use crate::formats::*;
    }
    pub mod io {
        pub use crate::storage::*;
    }
    pub mod validation {
        pub use crate::guards::*;
    }
}
pub mod formats;
pub mod guards {
    pub use crate::fs::guards::*;
}
pub mod storage {
    pub use crate::fs::storage::*;
}
pub mod fs {
    pub mod folders;
    pub mod guards;
    pub mod locations;
    pub mod names;
    pub mod storage;

    pub use folders::*;
    pub use guards::*;
    pub use locations::*;
    pub use names::*;
    pub use storage::*;
}
pub mod records;
pub mod json {
    pub use crate::records::*;
}
pub mod markup;
pub mod parquet;
pub mod path {
    pub mod utils {
        pub use crate::fs::*;
    }
}
pub mod services;
/// DataFrame returned by browser-capability tabular imports without requiring
/// the web shell to depend directly on the Polars crate.
pub type TabularDataFrame = polars::prelude::DataFrame;

/// Source/import owner module for data I/O operations.
pub mod source {
    pub use crate::services::operations::source::*;
}

/// Sink/export owner module for data I/O operations.
pub mod sink {
    pub use crate::services::operations::sink::*;
}

/// Format codec owner module for data I/O detection and boundaries.
pub mod format_codec {
    pub use crate::formats::*;
}

pub mod xml {
    pub use crate::markup::*;
}

pub mod directory_ops {
    pub use crate::fs::folders::*;
}

pub mod file_formats {
    pub use crate::formats::*;
}

pub mod file_io {
    pub use crate::storage::*;
}

pub mod file_validation {
    pub use crate::guards::*;
}

pub mod path_utils {
    pub use crate::fs::*;
}

// Re-export key types
pub use errors::{CsvConfigError, FileError, FileIoError, SerializationError};
