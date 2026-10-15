impl super::FileExportService {
    pub(super) fn ensure_native_excel_path_is_xlsx(
        file_path: &str,
    ) -> Result<(), super::FileExportError> {
        let extension = std::path::Path::new(file_path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase);
        if extension.as_deref() == Some("xlsx") {
            Ok(())
        } else {
            Err(super::FileExportError::UnsupportedFormat(
                "only native .xlsx Excel sinks are supported; legacy .xls and macro-enabled .xlsm workbooks remain unsupported".to_string(),
            ))
        }
    }

    /// Get supported export formats
    pub fn supported_formats(&self) -> Vec<super::super::FileFormat> {
        crate::file::formats::ALL_FILE_FORMATS
            .into_iter()
            .filter(|format| Self::sink_boundary(format).is_supported())
            .collect()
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

    pub(super) fn sink_boundary(
        format: &super::super::FileFormat,
    ) -> crate::file::formats::TabularFileBoundary {
        format.tabular_file_boundary(
            crate::file::formats::TabularFileDirection::Sink,
            Self::current_tabular_platform(),
        )
    }

    pub(super) fn ensure_sink_supported(
        boundary: crate::file::formats::TabularFileBoundary,
    ) -> Result<(), super::FileExportError> {
        if boundary.is_supported() {
            Ok(())
        } else {
            Err(super::FileExportError::UnsupportedFormat(
                boundary
                    .unsupported_reason()
                    .unwrap_or("tabular file sink is not supported")
                    .to_string(),
            ))
        }
    }
}
