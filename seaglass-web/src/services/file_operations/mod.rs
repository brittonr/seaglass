// File operations with UI integration

pub mod processing;

// Re-export local processing types
pub use processing::FileProcessingService;

// Re-export seaglass-core types that are needed by local code
pub use seaglass_data_io::services::file_operations::CsvProcessingConfig;

// Re-export csv_config module from seaglass-core for backwards compatibility
pub mod csv_config {
    pub use seaglass_data_io::services::file_operations::csv_config::*;
}
