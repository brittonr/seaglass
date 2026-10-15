//! Functional core: file format detection and configuration.

mod core;
mod delimiter;
mod engine;
mod handlers;
mod model;
mod separators;
mod setup;
#[cfg(test)]
mod tests;

pub use core::{
    detect_format_from_extension_request, detect_format_from_request,
    ensure_tabular_extension_supported, ensure_tabular_path_supported,
};
pub use delimiter::CsvDelimiter;
pub use engine::{FileContentRequest, FileFormatProcessor};
pub use model::{
    ExtensionDetectionRequest, FileFormat, FileFormatError, FormatDetection,
    FormatDetectionRequest, TabularFileBoundary, TabularFileDirection, TabularFilePlatform,
    TabularFileSupport, TabularFormatHandler, TabularFormatIdentity, ALL_FILE_FORMATS,
    PRESERVES_PACKED_EXTENSION, PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON,
    PRESERVES_TEXT_EXTENSION,
};
pub use separators::CsvDelimiterDetector;
pub use setup::CsvConfigBuilder;
