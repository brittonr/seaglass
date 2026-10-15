use super::*;
use polars::prelude::*;

impl TabularFormatIdentity for ExcelFormatHandler {
    fn format(&self) -> FileFormat {
        FileFormat::Excel
    }

    fn primary_extension(&self) -> &'static str {
        EXCEL_EXTENSION
    }

    fn extensions(&self) -> &'static [&'static str] {
        &[EXCEL_EXTENSION, LEGACY_EXCEL_EXTENSION]
    }

    fn mime_type(&self) -> &'static str {
        EXCEL_MIME_TYPE
    }
}

impl TabularFormatHandler for ExcelFormatHandler {
    fn supports_delimiter(&self) -> bool {
        false
    }

    fn supports_header_detection(&self) -> bool {
        true
    }

    fn supports_string_export(&self) -> bool {
        false
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each platform requires an explicit Excel support policy"
        )
    )]
    fn tabular_file_support(
        &self,
        _direction: TabularFileDirection,
        platform: TabularFilePlatform,
    ) -> TabularFileSupport {
        match platform {
            TabularFilePlatform::Native => TabularFileSupport::Supported,
            TabularFilePlatform::Wasm => TabularFileSupport::Unsupported {
                reason: WASM_EXCEL_UNSUPPORTED,
            },
        }
    }

    fn process_bytes(
        &self,
        content: &[u8],
        filename: &str,
        _csv_delimiter: Option<char>,
    ) -> Result<DataFrame, FileFormatError> {
        if !filename.to_ascii_lowercase().ends_with(".xlsx") {
            return Err(FileFormatError::UnsupportedFormat(
                LEGACY_EXCEL_UNSUPPORTED.to_string(),
            ));
        }
        crate::spreadsheet::read_excel_from_buffer(content)
            .map_err(|error| FileFormatError::ProcessingError(error.to_string()))
    }
}
