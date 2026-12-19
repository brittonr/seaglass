impl super::FileImportService {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn validate_import_budget(
        &self,
        file_path: &str,
    ) -> Result<(), super::FileImportError> {
        let metadata = std::fs::metadata(file_path)
            .map_err(|e| super::FileImportError::FileReadError(e.to_string()))?;
        let size_bytes = metadata.len();
        crate::file::validation::validate_file_size(
            crate::file::validation::FileSizeBytes(size_bytes),
            self.max_file_size_mib,
        )
        .map_err(|_| super::FileImportError::FileTooLarge {
            size_bytes,
            max_bytes: self.max_file_size_mib.0.saturating_mul(1_048_576),
        })
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn validate_import_budget(
        &self,
        _file_path: &str,
    ) -> Result<(), super::FileImportError> {
        Ok(())
    }

    fn current_tabular_platform() -> crate::file::formats::TabularFilePlatform {
        #[cfg(not(target_arch = "wasm32"))]
        {
            crate::file::formats::TabularFilePlatform::Native
        }
        #[cfg(target_arch = "wasm32")]
        {
            crate::file::formats::TabularFilePlatform::Wasm
        }
    }

    pub(super) fn source_boundary(
        format: &super::super::FileFormat,
    ) -> crate::file::formats::TabularFileBoundary {
        format.tabular_file_boundary(
            crate::file::formats::TabularFileDirection::Source,
            Self::current_tabular_platform(),
        )
    }

    pub(super) fn ensure_native_excel_path_is_supported(
        file_path: &str,
    ) -> Result<(), super::FileImportError> {
        let extension = std::path::Path::new(file_path)
            .extension()
            .and_then(|extension| extension.to_str());
        if extension.is_some_and(|extension| {
            extension.eq_ignore_ascii_case("xlsx") || extension.eq_ignore_ascii_case("xls")
        }) {
            Ok(())
        } else {
            Err(super::FileImportError::UnsupportedFormat(
                "only native .xlsx and bounded BIFF .xls Excel sources are supported; .xlsm is unsupported".to_string(),
            ))
        }
    }

    pub(super) fn ensure_source_supported(
        boundary: crate::file::formats::TabularFileBoundary,
    ) -> Result<(), super::FileImportError> {
        if boundary.is_supported() {
            Ok(())
        } else {
            Err(super::FileImportError::UnsupportedFormat(
                boundary
                    .unsupported_reason()
                    .unwrap_or("tabular file source is not supported")
                    .to_string(),
            ))
        }
    }

    /// Get path-based formats with executable import support on this target.
    pub fn supported_formats(&self) -> Vec<super::super::FileFormat> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            crate::file::formats::ALL_FILE_FORMATS
                .into_iter()
                .filter(|format| Self::source_boundary(format).is_supported())
                .collect()
        }
        #[cfg(target_arch = "wasm32")]
        {
            Vec::new()
        }
    }
}

impl Default for super::FileImportService {
    fn default() -> Self {
        Self::new()
    }
}
