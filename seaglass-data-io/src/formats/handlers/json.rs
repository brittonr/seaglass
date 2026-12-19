use super::*;
use polars::prelude::*;

impl TabularFormatIdentity for JsonFormatHandler {
    fn format(&self) -> FileFormat {
        FileFormat::Json
    }

    fn primary_extension(&self) -> &'static str {
        JSON_EXTENSION
    }

    fn extensions(&self) -> &'static [&'static str] {
        &[JSON_EXTENSION, "jsonl", "ndjson"]
    }

    fn mime_type(&self) -> &'static str {
        JSON_MIME_TYPE
    }
}

impl TabularFormatHandler for JsonFormatHandler {
    fn supports_delimiter(&self) -> bool {
        false
    }

    fn supports_header_detection(&self) -> bool {
        false
    }

    fn supports_string_export(&self) -> bool {
        true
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
            reason = "each platform requires an explicit JSON support policy"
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
                reason: WASM_JSON_UNSUPPORTED,
            },
        }
    }

    fn process_bytes(
        &self,
        content: &[u8],
        _filename: &str,
        _csv_delimiter: Option<char>,
    ) -> Result<DataFrame, FileFormatError> {
        crate::records::read_json_to_dataframe(content)
            .map_err(|error| FileFormatError::ProcessingError(error.to_string()))
    }
}
