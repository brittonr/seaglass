use polars::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FileFormat {
    Csv,
    Excel,
    Parquet,
    Json,
    Yaml,
    Toml,
    Xml,
}

/// Explicit in-memory request for filename-based format detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatDetectionRequest<'a> {
    pub filename: &'a str,
}

/// Explicit in-memory request for extension-based format detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtensionDetectionRequest<'a> {
    pub extension: &'a str,
}

/// Pure extension-based format detection result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatDetection {
    pub format: FileFormat,
    pub normalized_extension: String,
}

/// Tabular file boundary direction for executable support checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TabularFileDirection {
    Source,
    Sink,
}

/// Platform boundary for tabular file I/O support checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TabularFilePlatform {
    Native,
    Wasm,
}

/// Executable source/sink support for a detected file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabularFileSupport {
    Supported,
    Unsupported { reason: &'static str },
}

impl TabularFileSupport {
    pub fn is_supported(self) -> bool {
        matches!(self, TabularFileSupport::Supported)
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each support state has a distinct public reason contract"
        )
    )]
    pub fn unsupported_reason(self) -> Option<&'static str> {
        match self {
            TabularFileSupport::Supported => None,
            TabularFileSupport::Unsupported { reason } => Some(reason),
        }
    }
}

/// Resolved tabular file I/O boundary for import/export shell paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabularFileBoundary {
    pub format: FileFormat,
    pub direction: TabularFileDirection,
    pub platform: TabularFilePlatform,
    pub support: TabularFileSupport,
}

impl TabularFileBoundary {
    pub fn is_supported(&self) -> bool {
        self.support.is_supported()
    }

    pub fn unsupported_reason(&self) -> Option<&'static str> {
        self.support.unsupported_reason()
    }
}

/// Errors that can occur during file format operations
#[derive(thiserror::Error, Debug)]
pub enum FileFormatError {
    #[error("Unsupported file format: {0}")]
    UnsupportedFormat(String),

    #[error("{reason}")]
    PreservesTabularDataIoUnsupported { reason: &'static str },

    #[error("Invalid extension: {0}")]
    InvalidExtension(String),

    #[error("Invalid filename: {0}")]
    InvalidFilename(String),

    #[error("File processing error: {0}")]
    ProcessingError(String),

    #[error("CSV error: {0}")]
    CsvError(String),
}

pub(super) const TABULAR_FORMAT_HANDLER_COUNT: usize = 7;

pub(super) const CSV_EXTENSION: &str = "csv";
pub(super) const EXCEL_EXTENSION: &str = "xlsx";
pub(super) const LEGACY_EXCEL_EXTENSION: &str = "xls";
pub(super) const PARQUET_EXTENSION: &str = "parquet";
pub(super) const JSON_EXTENSION: &str = "json";
pub(super) const YAML_EXTENSION: &str = "yaml";
pub(super) const YAML_SHORT_EXTENSION: &str = "yml";
pub(super) const TOML_EXTENSION: &str = "toml";
pub(super) const XML_EXTENSION: &str = "xml";
pub const PRESERVES_TEXT_EXTENSION: &str = "pr";
pub const PRESERVES_PACKED_EXTENSION: &str = "prb";
pub const PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON: &str = "Preserves (.pr/.prb) pipeline/rule/mapping/catalog/receipt support is typed non-tabular interchange only; arbitrary tabular source/sink I/O is unsupported until a schema-bound table contract, bounded row/column/depth policy, canonical semantics, native/browser parity, and promotion evidence are implemented";

pub(super) const CSV_MIME_TYPE: &str = "text/csv";
pub(super) const EXCEL_MIME_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
pub(super) const PARQUET_MIME_TYPE: &str = "application/vnd.apache.parquet";
pub(super) const JSON_MIME_TYPE: &str = "application/json";
pub(super) const YAML_MIME_TYPE: &str = "application/x-yaml";
pub(super) const TOML_MIME_TYPE: &str = "application/toml";
pub(super) const XML_MIME_TYPE: &str = "application/xml";

pub(super) const WASM_CSV_SOURCE_UNSUPPORTED: &str =
    "WASM CSV source support requires browser byte input, not path-based file I/O";
pub(super) const WASM_CSV_SINK_UNSUPPORTED: &str =
    "WASM CSV sink support is not implemented by the file service";
pub(super) const WASM_PARQUET_UNSUPPORTED: &str =
    "Parquet file source/sink support is native-only in the current file service";
pub(super) const WASM_EXCEL_UNSUPPORTED: &str =
    "Excel path-based source/sink support is native-only; browser-granted File bytes can import bounded .xls/.xlsx workbooks";
pub(super) const WASM_JSON_UNSUPPORTED: &str =
    "JSON path-based file source/sink support is native-only; use in-memory JSON content in WASM";
pub(super) const WASM_XML_UNSUPPORTED: &str = "XML path-based file source/sink support is native-only; use browser-granted bytes with explicit row/column mappings for external XML";
pub(super) const UNSUPPORTED_TABULAR_MATRIX_REASON: &str =
    "format is not part of the CSV/Parquet/Excel/JSON/generated XML tabular source/sink matrix";
pub(super) const UNSUPPORTED_EXCEL_CONTENT_EXTENSION: &str = "Excel byte import requires .xlsx or BIFF .xls; macro-enabled .xlsm and other extensions remain unsupported";
pub(super) const PARQUET_PROCESSING_UNSUPPORTED: &str =
    "Parquet processing requires separate implementation";

pub const ALL_FILE_FORMATS: [FileFormat; TABULAR_FORMAT_HANDLER_COUNT] = [
    FileFormat::Csv,
    FileFormat::Json,
    FileFormat::Parquet,
    FileFormat::Excel,
    FileFormat::Xml,
    FileFormat::Yaml,
    FileFormat::Toml,
];

pub trait TabularFormatIdentity: Sync {
    fn format(&self) -> FileFormat;
    fn primary_extension(&self) -> &'static str;
    fn extensions(&self) -> &'static [&'static str];
    fn mime_type(&self) -> &'static str;
}

pub trait TabularFormatHandler: TabularFormatIdentity {
    fn supports_delimiter(&self) -> bool;
    fn supports_header_detection(&self) -> bool;
    fn supports_string_export(&self) -> bool;
    fn tabular_file_support(
        &self,
        direction: TabularFileDirection,
        platform: TabularFilePlatform,
    ) -> TabularFileSupport;
    fn process_bytes(
        &self,
        content: &[u8],
        filename: &str,
        csv_delimiter: Option<char>,
    ) -> Result<DataFrame, FileFormatError>;
}
