use super::*;
use polars::prelude::*;

impl TabularFormatIdentity for XmlFormatHandler {
    fn format(&self) -> FileFormat {
        FileFormat::Xml
    }

    fn primary_extension(&self) -> &'static str {
        XML_EXTENSION
    }

    fn extensions(&self) -> &'static [&'static str] {
        &[XML_EXTENSION]
    }

    fn mime_type(&self) -> &'static str {
        XML_MIME_TYPE
    }
}

impl TabularFormatHandler for XmlFormatHandler {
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
            reason = "each platform requires an explicit XML support policy"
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
                reason: WASM_XML_UNSUPPORTED,
            },
        }
    }

    fn process_bytes(
        &self,
        content: &[u8],
        _filename: &str,
        _csv_delimiter: Option<char>,
    ) -> Result<DataFrame, FileFormatError> {
        let text = std::str::from_utf8(content)
            .map_err(|error| FileFormatError::ProcessingError(error.to_string()))?;
        crate::markup::read_generated_xml_to_dataframe(text)
            .map_err(|error| FileFormatError::ProcessingError(error.to_string()))
    }
}
