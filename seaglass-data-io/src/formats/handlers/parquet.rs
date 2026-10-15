use super::*;
use polars::prelude::*;

impl TabularFormatIdentity for ParquetFormatHandler {
    fn format(&self) -> FileFormat {
        FileFormat::Parquet
    }

    fn primary_extension(&self) -> &'static str {
        PARQUET_EXTENSION
    }

    fn extensions(&self) -> &'static [&'static str] {
        &[PARQUET_EXTENSION]
    }

    fn mime_type(&self) -> &'static str {
        PARQUET_MIME_TYPE
    }
}

impl TabularFormatHandler for ParquetFormatHandler {
    fn supports_delimiter(&self) -> bool {
        false
    }

    fn supports_header_detection(&self) -> bool {
        false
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
            reason = "each platform requires an explicit Parquet support policy"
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
                reason: WASM_PARQUET_UNSUPPORTED,
            },
        }
    }

    fn process_bytes(
        &self,
        _content: &[u8],
        _filename: &str,
        _csv_delimiter: Option<char>,
    ) -> Result<DataFrame, FileFormatError> {
        Err(FileFormatError::ProcessingError(
            PARQUET_PROCESSING_UNSUPPORTED.to_string(),
        ))
    }
}
