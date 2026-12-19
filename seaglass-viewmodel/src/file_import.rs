//! File import materialization intent boundary.
//!
//! Functional core validates file import facts and plans command-ready metadata.
//! The adapter delegates tabular parsing to `seaglass-data-io` and converts the
//! concrete backend table into a shared handle before web shell code dispatches
//! commands.

use seaglass_data_io::file_formats::FileFormat;
use seaglass_data_io::services::file_operations::csv_config::DelimiterMode;
use seaglass_data_io::services::file_operations::{CsvProcessingConfig, content_parser};
use seaglass_dataframe_model::shared_df::{IntoSharedDataFrame, SharedDataFrame};

/// Explicit facts supplied by the browser/file-import shell.
#[derive(Debug, Clone, Copy)]
pub struct FileImportFacts<'a> {
    pub file_name: &'a str,
    pub content: &'a str,
    pub config: &'a CsvProcessingConfig,
}

/// Backend-neutral metadata exposed to shell code for logging and status text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileImportMetadata {
    pub detected_format: FileFormat,
    pub detected_delimiter: Option<char>,
    pub row_count: usize,
    pub column_count: usize,
}

/// Pure command-ready plan that does not carry backend table values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileImportPlan {
    pub file_name: String,
    pub metadata: FileImportMetadata,
}

/// Command-ready data-file load intent.
#[derive(Clone)]
pub struct FileLoadIntent {
    pub file_name: String,
    pub dataframe: SharedDataFrame,
    pub metadata: FileImportMetadata,
}

/// Structured errors for data-file import planning and materialization.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum FileImportIntentError {
    #[error("empty file name")]
    EmptyFileName,

    #[error("empty CSV encoding")]
    EmptyEncoding,

    #[error("empty custom delimiter")]
    EmptyCustomDelimiter,

    #[error("custom delimiter must be exactly one ASCII byte")]
    InvalidCustomDelimiter,

    #[error("unsupported format: {0:?}")]
    UnsupportedFormat(FileFormat),

    #[error("materialization failed: {0}")]
    MaterializationFailed(String),
}

impl From<content_parser::ContentParseError> for FileImportIntentError {
    fn from(error: content_parser::ContentParseError) -> Self {
        match error {
            content_parser::ContentParseError::ParseFailed(message) => {
                Self::MaterializationFailed(message)
            }
            content_parser::ContentParseError::EmptyCustomDelimiter => Self::EmptyCustomDelimiter,
            content_parser::ContentParseError::InvalidCustomDelimiter => {
                Self::InvalidCustomDelimiter
            }
            content_parser::ContentParseError::UnsupportedFormat(format) => {
                Self::UnsupportedFormat(format)
            }
            content_parser::ContentParseError::TabularDataIoUnsupported(message) => {
                Self::MaterializationFailed(message)
            }
        }
    }
}

/// Pure validation for shell-supplied import facts.
pub fn validate_file_import_facts(facts: FileImportFacts<'_>) -> Result<(), FileImportIntentError> {
    if facts.file_name.trim().is_empty() {
        return Err(FileImportIntentError::EmptyFileName);
    }

    if facts.config.encoding.trim().is_empty() {
        return Err(FileImportIntentError::EmptyEncoding);
    }

    if matches!(facts.config.delimiter_mode, DelimiterMode::Custom) {
        content_parser::parse_custom_delimiter(facts.config.custom_delimiter.as_deref())?;
    }
    Ok(())
}

/// Pure planning step from owner materialization metadata to command-ready facts.
pub fn plan_file_load_intent(
    facts: FileImportFacts<'_>,
    owner_result: Result<FileImportMetadata, FileImportIntentError>,
) -> Result<FileImportPlan, FileImportIntentError> {
    validate_file_import_facts(facts)?;
    let metadata = owner_result?;

    Ok(FileImportPlan {
        file_name: facts.file_name.to_string(),
        metadata,
    })
}

/// Adapter boundary: materialize file content and return a shared load intent.
pub fn materialize_file_load_intent(
    facts: FileImportFacts<'_>,
) -> Result<FileLoadIntent, FileImportIntentError> {
    validate_file_import_facts(facts)?;

    let parsed = content_parser::parse_file_content(content_parser::ParseFileContentRequest {
        filename: facts.file_name,
        content: facts.content,
        csv_config: facts.config,
    })
    .map_err(FileImportIntentError::from)?;

    let metadata = metadata_from_parsed_content(&parsed);
    let dataframe = parsed.dataframe.into_shared();
    let plan = plan_file_load_intent(facts, Ok(metadata))?;

    Ok(FileLoadIntent {
        file_name: plan.file_name,
        dataframe,
        metadata: plan.metadata,
    })
}

fn metadata_from_parsed_content(parsed: &content_parser::ParsedContent) -> FileImportMetadata {
    FileImportMetadata {
        detected_format: parsed.detected_format,
        detected_delimiter: parsed.detected_delimiter,
        row_count: parsed.row_count,
        column_count: parsed.column_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_CSV_FILENAME: &str = "people.csv";
    const VALID_CSV_CONTENT: &str = "name,age\nAlice,30\nBob,25\n";
    const MALFORMED_JSON_FILENAME: &str = "people.json";
    const MALFORMED_JSON_CONTENT: &str = "[{not valid json]";
    const UNSUPPORTED_YAML_FILENAME: &str = "people.yaml";
    const UNSUPPORTED_YAML_CONTENT: &str = "name: Alice";
    const PRESERVES_FILENAME: &str = "people.pr";
    const OWNER_FAILURE: &str = "owner adapter unavailable";
    const EXPECTED_PEOPLE_ROWS: usize = 2;
    const EXPECTED_PEOPLE_COLUMNS: usize = 2;
    const EXPECTED_NAME_COLUMN: &str = "name";
    const EXPECTED_AGE_COLUMN: &str = "age";
    const EXPECTED_CSV_DELIMITER: char = ',';

    fn valid_facts(config: &CsvProcessingConfig) -> FileImportFacts<'_> {
        FileImportFacts {
            file_name: VALID_CSV_FILENAME,
            content: VALID_CSV_CONTENT,
            config,
        }
    }

    fn valid_metadata() -> FileImportMetadata {
        FileImportMetadata {
            detected_format: FileFormat::Csv,
            detected_delimiter: Some(EXPECTED_CSV_DELIMITER),
            row_count: EXPECTED_PEOPLE_ROWS,
            column_count: EXPECTED_PEOPLE_COLUMNS,
        }
    }

    fn invalid_custom_delimiter_config() -> CsvProcessingConfig {
        let mut config = CsvProcessingConfig::default();
        config.delimiter_mode = DelimiterMode::Custom;
        config.custom_delimiter = None;
        config
    }

    #[test]
    fn file_import_plan_accepts_valid_owner_metadata() {
        let config = CsvProcessingConfig::default();
        let plan = plan_file_load_intent(valid_facts(&config), Ok(valid_metadata()));

        match plan {
            Ok(plan) => {
                assert_eq!(plan.file_name, VALID_CSV_FILENAME);
                assert_eq!(plan.metadata, valid_metadata());
            }
            Err(error) => panic!("valid owner metadata should plan: {error}"),
        }
    }

    #[test]
    fn file_import_plan_rejects_empty_filename() {
        let config = CsvProcessingConfig::default();
        let error = plan_file_load_intent(
            FileImportFacts {
                file_name: " ",
                content: VALID_CSV_CONTENT,
                config: &config,
            },
            Ok(valid_metadata()),
        );

        assert_eq!(error, Err(FileImportIntentError::EmptyFileName));
    }

    #[test]
    fn file_import_plan_rejects_missing_custom_delimiter() {
        let config = invalid_custom_delimiter_config();
        let error = plan_file_load_intent(valid_facts(&config), Ok(valid_metadata()));

        assert_eq!(error, Err(FileImportIntentError::EmptyCustomDelimiter));
    }

    #[test]
    fn file_import_plan_rejects_multibyte_custom_delimiter() {
        let config = CsvProcessingConfig {
            delimiter_mode: DelimiterMode::Custom,
            custom_delimiter: Some("é".to_string()),
            ..Default::default()
        };
        let error = plan_file_load_intent(valid_facts(&config), Ok(valid_metadata()))
            .expect_err("import planning must reject delimiters the byte parser cannot represent");

        assert_eq!(error, FileImportIntentError::InvalidCustomDelimiter);
    }

    #[test]
    fn file_import_plan_maps_owner_adapter_error() {
        let config = CsvProcessingConfig::default();
        let error = plan_file_load_intent(
            valid_facts(&config),
            Err(FileImportIntentError::MaterializationFailed(
                OWNER_FAILURE.to_string(),
            )),
        );

        assert_eq!(
            error,
            Err(FileImportIntentError::MaterializationFailed(
                OWNER_FAILURE.to_string(),
            ))
        );
    }

    #[test]
    fn file_import_adapter_materializes_valid_csv_as_shared_intent() {
        let config = CsvProcessingConfig::default();
        let intent = materialize_file_load_intent(valid_facts(&config));

        match intent {
            Ok(intent) => {
                assert_eq!(intent.file_name, VALID_CSV_FILENAME);
                assert_eq!(intent.metadata, valid_metadata());
                assert_eq!(intent.dataframe.height(), EXPECTED_PEOPLE_ROWS);
                assert_eq!(intent.dataframe.width(), EXPECTED_PEOPLE_COLUMNS);
                let columns = intent.dataframe.get_column_names();
                assert!(
                    columns
                        .iter()
                        .any(|name| name.as_str() == EXPECTED_NAME_COLUMN)
                );
                assert!(
                    columns
                        .iter()
                        .any(|name| name.as_str() == EXPECTED_AGE_COLUMN)
                );
            }
            Err(error) => panic!("valid CSV should materialize: {error}"),
        }
    }

    #[test]
    fn file_import_adapter_rejects_malformed_json() {
        let config = CsvProcessingConfig::default();
        let error = materialize_file_load_intent(FileImportFacts {
            file_name: MALFORMED_JSON_FILENAME,
            content: MALFORMED_JSON_CONTENT,
            config: &config,
        });

        assert!(matches!(
            error,
            Err(FileImportIntentError::MaterializationFailed(message)) if !message.is_empty()
        ));
    }

    #[test]
    fn file_import_adapter_rejects_unsupported_yaml() {
        let config = CsvProcessingConfig::default();
        let error = materialize_file_load_intent(FileImportFacts {
            file_name: UNSUPPORTED_YAML_FILENAME,
            content: UNSUPPORTED_YAML_CONTENT,
            config: &config,
        });

        assert!(matches!(
            error,
            Err(FileImportIntentError::UnsupportedFormat(FileFormat::Yaml))
        ));
    }

    #[test]
    fn browser_import_adapter_rejects_preserves_before_dataframe_materialization() {
        let config = CsvProcessingConfig::default();
        let error = materialize_file_load_intent(FileImportFacts {
            file_name: PRESERVES_FILENAME,
            content: VALID_CSV_CONTENT,
            config: &config,
        });

        assert!(matches!(
            error,
            Err(FileImportIntentError::MaterializationFailed(ref message))
                if message == seaglass_data_io::formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
        ));
    }

    #[test]
    fn file_import_adapter_rejects_invalid_csv_config_before_parser() {
        let config = invalid_custom_delimiter_config();
        let error = materialize_file_load_intent(valid_facts(&config));

        assert!(matches!(
            error,
            Err(FileImportIntentError::EmptyCustomDelimiter)
        ));
    }
}
