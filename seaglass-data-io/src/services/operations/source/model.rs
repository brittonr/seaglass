/// Information about an imported file
#[derive(Debug, Clone)]
pub struct FileInfo {
    pub filename: String,
    pub format: super::super::FileFormat,
    pub size_bytes: usize,
    pub row_count: usize,
    pub column_count: usize,
}

#[derive(thiserror::Error, Debug)]
pub enum FileImportError {
    #[error("Unsupported file format: {0}")]
    UnsupportedFormat(String),

    #[error("CSV parsing error: {0}")]
    CsvError(String),

    #[error("Excel parsing error: {0}")]
    ExcelError(String),

    #[error("Parquet parsing error: {0}")]
    ParquetError(String),

    #[error("JSON parsing error: {0}")]
    JsonError(String),

    #[error("XML parsing error: {0}")]
    XmlError(String),

    #[error("File read error: {0}")]
    FileReadError(String),

    #[error("File import budget exceeded: file is {size_bytes} bytes, limit is {max_bytes} bytes")]
    FileTooLarge { size_bytes: u64, max_bytes: u64 },

    #[error("Invalid file content")]
    InvalidContent,
}
