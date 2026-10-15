//! File processing compatibility facade.
//!
//! Web code keeps browser and command-dispatch effects, while data-file
//! materialization is delegated to the viewmodel owner boundary.

use seaglass_data_io::file_formats::FileFormat;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_viewmodel::file_import::{
    materialize_file_load_intent, FileImportFacts, FileImportIntentError, FileImportMetadata,
};

use super::csv_config::CsvProcessingConfig;

/// Result of processing file content behind the owner boundary.
#[derive(Clone)]
pub struct ProcessedFileResult {
    pub shared_dataframe: SharedDataFrame,
    pub detected_format: FileFormat,
    pub processing_metadata: ProcessingMetadata,
}

/// Metadata about the processing operation.
pub type ProcessingMetadata = FileImportMetadata;

/// File processing compatibility error.
pub type FileProcessingError = FileImportIntentError;

/// Compatibility service for callers that still use the web file-operations module.
pub struct FileProcessingService;

impl FileProcessingService {
    /// Process file content based on filename and content.
    pub fn process_file_content(
        filename: &str,
        content: &str,
        csv_config: &CsvProcessingConfig,
    ) -> Result<ProcessedFileResult, FileProcessingError> {
        let intent = materialize_file_load_intent(FileImportFacts {
            file_name: filename,
            content,
            config: csv_config,
        })?;

        Ok(ProcessedFileResult {
            shared_dataframe: intent.dataframe,
            detected_format: intent.metadata.detected_format,
            processing_metadata: intent.metadata,
        })
    }
}
