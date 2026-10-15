use super::*;
use polars::prelude::*;

impl TabularFormatIdentity for YamlFormatHandler {
    fn format(&self) -> FileFormat {
        FileFormat::Yaml
    }

    fn primary_extension(&self) -> &'static str {
        YAML_EXTENSION
    }

    fn extensions(&self) -> &'static [&'static str] {
        &[YAML_EXTENSION, YAML_SHORT_EXTENSION]
    }

    fn mime_type(&self) -> &'static str {
        YAML_MIME_TYPE
    }
}

impl TabularFormatHandler for YamlFormatHandler {
    fn supports_delimiter(&self) -> bool {
        false
    }

    fn supports_header_detection(&self) -> bool {
        false
    }

    fn supports_string_export(&self) -> bool {
        false
    }

    fn tabular_file_support(
        &self,
        _direction: TabularFileDirection,
        _platform: TabularFilePlatform,
    ) -> TabularFileSupport {
        TabularFileSupport::Unsupported {
            reason: UNSUPPORTED_TABULAR_MATRIX_REASON,
        }
    }

    fn process_bytes(
        &self,
        _content: &[u8],
        _filename: &str,
        _csv_delimiter: Option<char>,
    ) -> Result<DataFrame, FileFormatError> {
        Err(FileFormatError::ProcessingError(
            UNSUPPORTED_TABULAR_MATRIX_REASON.to_string(),
        ))
    }
}
