use super::model::*;

const POSIX_PATH_SEPARATOR: char = '/';
const WINDOWS_PATH_SEPARATOR: char = '\\';

pub fn detect_format_from_request(
    request: FormatDetectionRequest<'_>,
) -> Result<FormatDetection, FileFormatError> {
    let normalized_extension = request
        .filename
        .split('.')
        .next_back()
        .ok_or_else(|| FileFormatError::InvalidFilename(request.filename.to_string()))?;

    detect_format_from_extension_request(ExtensionDetectionRequest {
        extension: normalized_extension,
    })
    .map_err(|error| filename_detection_error(error, request.filename))
}

pub fn ensure_tabular_path_supported(filename: &str) -> Result<(), FileFormatError> {
    let basename = filename
        .rsplit([POSIX_PATH_SEPARATOR, WINDOWS_PATH_SEPARATOR])
        .next()
        .unwrap_or(filename);
    let Some((_, extension)) = basename.rsplit_once('.') else {
        return Ok(());
    };
    let normalized_extension = extension.trim().to_lowercase();
    reject_preserves_extension(&normalized_extension)
}

pub fn ensure_tabular_extension_supported(extension: &str) -> Result<(), FileFormatError> {
    let normalized_extension = normalize_extension_fact(extension)?;
    reject_preserves_extension(&normalized_extension)
}

fn reject_preserves_extension(normalized_extension: &str) -> Result<(), FileFormatError> {
    if matches!(
        normalized_extension,
        PRESERVES_TEXT_EXTENSION | PRESERVES_PACKED_EXTENSION
    ) {
        return Err(FileFormatError::PreservesTabularDataIoUnsupported {
            reason: PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON,
        });
    }
    Ok(())
}

pub fn detect_format_from_extension_request(
    request: ExtensionDetectionRequest<'_>,
) -> Result<FormatDetection, FileFormatError> {
    let normalized_extension = normalize_extension_fact(request.extension)?;
    ensure_tabular_extension_supported(&normalized_extension)?;
    let format = super::handlers::handler_for_extension(&normalized_extension)
        .map(TabularFormatIdentity::format)
        .ok_or_else(|| FileFormatError::UnsupportedFormat(normalized_extension.clone()))?;

    Ok(FormatDetection {
        format,
        normalized_extension,
    })
}

fn normalize_extension_fact(extension: &str) -> Result<String, FileFormatError> {
    let trimmed = extension.trim();
    if trimmed.is_empty() {
        return Err(FileFormatError::InvalidExtension(
            "empty extension".to_string(),
        ));
    }
    if has_extension_fact_separator(trimmed) {
        return Err(FileFormatError::InvalidExtension(trimmed.to_string()));
    }
    Ok(trimmed.to_lowercase())
}

fn has_extension_fact_separator(extension: &str) -> bool {
    extension.contains('.')
        || extension.contains(POSIX_PATH_SEPARATOR)
        || extension.contains(WINDOWS_PATH_SEPARATOR)
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "filename error conversion allocates runtime diagnostic text"
    )
)]
fn filename_detection_error(error: FileFormatError, filename: &str) -> FileFormatError {
    match error {
        FileFormatError::InvalidExtension(_) => {
            FileFormatError::InvalidFilename(filename.to_string())
        }
        other => other,
    }
}

impl FileFormat {
    pub fn handler(&self) -> &'static dyn TabularFormatHandler {
        super::handlers::handler_for_format(*self)
    }

    /// Detect file format from filename extension
    ///
    /// Consolidates the repeated file format detection logic found in:
    /// - file_import_service.rs
    /// - file_processing_service.rs
    /// - Plus 4+ other locations identified in analysis
    pub fn from_filename(filename: &str) -> Result<Self, FileFormatError> {
        detect_format_from_request(FormatDetectionRequest { filename })
            .map(|detection| detection.format)
    }

    /// Get file extension for this format
    pub fn extension(&self) -> &'static str {
        self.handler().primary_extension()
    }

    /// Get MIME type for this format
    pub fn mime_type(&self) -> &'static str {
        self.handler().mime_type()
    }

    /// Check if format supports delimiter customization
    pub fn supports_delimiter(&self) -> bool {
        self.handler().supports_delimiter()
    }

    /// Check if format supports header detection
    pub fn supports_header_detection(&self) -> bool {
        self.handler().supports_header_detection()
    }

    /// Check if format supports in-memory string export.
    pub fn supports_string_export(&self) -> bool {
        self.handler().supports_string_export()
    }

    /// Resolve a tabular file source/sink boundary independently from
    /// extension detection.
    pub fn tabular_file_boundary(
        &self,
        direction: TabularFileDirection,
        platform: TabularFilePlatform,
    ) -> TabularFileBoundary {
        TabularFileBoundary {
            format: *self,
            direction,
            platform,
            support: self.tabular_file_support(direction, platform),
        }
    }

    /// Check executable tabular file source/sink support independently from
    /// extension detection.
    pub fn tabular_file_support(
        &self,
        direction: TabularFileDirection,
        platform: TabularFilePlatform,
    ) -> TabularFileSupport {
        self.handler().tabular_file_support(direction, platform)
    }

    /// Create FileFormat from extension string
    pub fn from_extension(ext: &str) -> Result<Self, FileFormatError> {
        detect_format_from_extension_request(ExtensionDetectionRequest { extension: ext })
            .map(|detection| detection.format)
            .map_err(|error| match error {
                FileFormatError::PreservesTabularDataIoUnsupported { .. } => error,
                _ => {
                    FileFormatError::UnsupportedFormat(format!("Unsupported file extension: {ext}"))
                }
            })
    }

    /// Get file extension for this format
    pub fn file_extension(&self) -> &'static str {
        self.extension()
    }
}
