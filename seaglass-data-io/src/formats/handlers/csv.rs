use super::*;
use polars::prelude::*;

impl TabularFormatIdentity for CsvFormatHandler {
    fn format(&self) -> FileFormat {
        FileFormat::Csv
    }

    fn primary_extension(&self) -> &'static str {
        CSV_EXTENSION
    }

    fn extensions(&self) -> &'static [&'static str] {
        &[CSV_EXTENSION]
    }

    fn mime_type(&self) -> &'static str {
        CSV_MIME_TYPE
    }
}

impl TabularFormatHandler for CsvFormatHandler {
    fn supports_delimiter(&self) -> bool {
        true
    }

    fn supports_header_detection(&self) -> bool {
        true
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
    fn tabular_file_support(
        &self,
        direction: TabularFileDirection,
        platform: TabularFilePlatform,
    ) -> TabularFileSupport {
        match (direction, platform) {
            (_, TabularFilePlatform::Native) => TabularFileSupport::Supported,
            (TabularFileDirection::Source, TabularFilePlatform::Wasm) => {
                TabularFileSupport::Unsupported {
                    reason: WASM_CSV_SOURCE_UNSUPPORTED,
                }
            }
            (TabularFileDirection::Sink, TabularFilePlatform::Wasm) => {
                TabularFileSupport::Unsupported {
                    reason: WASM_CSV_SINK_UNSUPPORTED,
                }
            }
        }
    }

    fn process_bytes(
        &self,
        content: &[u8],
        _filename: &str,
        csv_delimiter: Option<char>,
    ) -> Result<DataFrame, FileFormatError> {
        let text = std::str::from_utf8(content)
            .map_err(|error| FileFormatError::ProcessingError(error.to_string()))?;
        super::super::engine::FileFormatProcessor::process_csv(text, csv_delimiter)
    }
}
