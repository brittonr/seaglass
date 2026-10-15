#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Compatibility facade for data I/O and durable pipeline file formats.
//!
//! New data-file readers/writers live in `seaglass-data-io`. Durable pipeline
//! serialization lives in `seaglass-pipeline-io`.

pub use seaglass_data_io::{
    csv, directory_ops, errors, excel, file_formats, file_io, file_validation, path_utils, services,
};
pub use seaglass_pipeline_io::pipeline_format;

// Re-export key types
pub use errors::{CsvConfigError, FileError, FileIoError, SerializationError};
