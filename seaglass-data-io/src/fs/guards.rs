// src/utils/file_validation.rs
//! Functional core: file validation and type detection
//! Extracted from UI components to enable unit testing

const BYTES_PER_MEBIBYTE_U64: u64 = 1_048_576;
const BYTES_PER_MEBIBYTE_F64: f64 = 1_048_576.0;

/// Errors that can occur during file validation
#[derive(thiserror::Error, Debug)]
pub enum FileValidationError {
    #[error("No file extension found in path: {path}")]
    NoExtension { path: String },

    #[error("Unsupported file type: .{extension}")]
    UnsupportedExtension { extension: String },

    #[error("File path cannot be empty")]
    EmptyPath,

    #[error("File path contains invalid characters")]
    InvalidCharacters,

    #[error("File path is too long (max 260 characters)")]
    PathTooLong,

    #[error("File size ({size_mb:.1} MB) exceeds maximum allowed size ({max_mb} MB)")]
    FileTooLarge { size_mb: f64, max_mb: u64 },

    #[error("File not found: {path}")]
    FileNotFound { path: String },

    #[error("Directory not found: {path}")]
    DirectoryNotFound { path: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileSizeBytes(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileSizeLimitMebibytes(pub u64);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FileType {
    Csv,
    Excel,
    Parquet,
    Json,
}

impl FileType {
    /// Get the file extension for this type
    pub fn extension(&self) -> &'static str {
        match self {
            FileType::Csv => "csv",
            FileType::Excel => "xlsx",
            FileType::Parquet => "parquet",
            FileType::Json => "json",
        }
    }

    /// Get the MIME type for this file type
    pub fn mime_type(&self) -> &'static str {
        match self {
            FileType::Csv => "text/csv",
            FileType::Excel => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            FileType::Parquet => "application/octet-stream",
            FileType::Json => "application/json",
        }
    }
}

/// Validates file extension and returns the file type
pub fn validate_file_extension(filename: &str) -> Result<FileType, FileValidationError> {
    let path = std::path::Path::new(filename);
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .ok_or_else(|| FileValidationError::NoExtension {
            path: filename.to_string(),
        })?
        .to_lowercase();

    debug_assert!(
        !extension.is_empty(),
        "extension should not be empty after successful validation"
    );
    debug_assert!(extension.is_ascii(), "extension should be ASCII");

    match extension.as_str() {
        "csv" => Ok(FileType::Csv),
        "xlsx" | "xlsm" => Ok(FileType::Excel),
        "xls" => Ok(FileType::Excel), // Legacy Excel format
        "parquet" => Ok(FileType::Parquet),
        "json" => Ok(FileType::Json),
        _ => Err(FileValidationError::UnsupportedExtension { extension }),
    }
}

/// Validates if a file path is valid
pub fn validate_file_path(path: &str) -> Result<(), FileValidationError> {
    if path.trim().is_empty() {
        return Err(FileValidationError::EmptyPath);
    }

    // Check for invalid characters (basic validation)
    if path.contains('\0') {
        return Err(FileValidationError::InvalidCharacters);
    }

    // Check if path is too long (common limit is 260 on Windows)
    if path.len() > 260 {
        return Err(FileValidationError::PathTooLong);
    }

    Ok(())
}

/// Formats an error message for file operations
pub fn format_file_error(error: &str, filename: Option<&str>) -> String {
    match filename {
        Some(name) => format!("Error processing '{name}': {error}"),
        None => format!("Error: {error}"),
    }
}

/// Gets the display name for a file (without full path)
pub fn get_file_display_name(full_path: &str) -> String {
    std::path::Path::new(full_path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(full_path)
        .to_string()
}

/// Validates file size (returns error if too large)
pub fn validate_file_size(
    size: FileSizeBytes,
    max_size: FileSizeLimitMebibytes,
) -> Result<(), FileValidationError> {
    let max_bytes = max_size.0.saturating_mul(BYTES_PER_MEBIBYTE_U64);
    if size.0 > max_bytes {
        let size_mb = size.0 as f64 / BYTES_PER_MEBIBYTE_F64;
        Err(FileValidationError::FileTooLarge {
            size_mb,
            max_mb: max_size.0,
        })
    } else {
        Ok(())
    }
}

/// Suggests the best output format based on input file type and data characteristics
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every input file type requires an explicit output recommendation"
    )
)]
pub fn suggest_output_format(input_type: FileType, has_complex_types: bool) -> FileType {
    match input_type {
        FileType::Excel => {
            // Excel files often have formatting that's lost in CSV
            if has_complex_types {
                FileType::Parquet
            } else {
                FileType::Csv
            }
        }
        FileType::Json => {
            // JSON often has nested structures better preserved in Parquet
            FileType::Parquet
        }
        FileType::Parquet => FileType::Parquet, // Keep efficient format
        FileType::Csv => {
            if has_complex_types {
                FileType::Parquet
            } else {
                FileType::Csv
            }
        }
    }
}

/// Creates the accept attribute string for file input
pub fn get_accept_attribute(types: &[FileType]) -> String {
    types
        .iter()
        .map(|t| format!(".{}", t.extension()))
        .collect::<Vec<_>>()
        .join(",")
}
