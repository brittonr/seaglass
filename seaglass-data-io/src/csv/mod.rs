//! Functional core: CSV parsing, detection, and type inference
//!
//! This module provides comprehensive CSV handling capabilities including:
//! - Automatic format detection (delimiter, quotes, headers, column types)
//! - Configurable parsing with various options
//! - Type inference and automatic conversion
//! - Support for large files and streaming
//! - Excel file integration
//!
//! # Example
//!
//! ```rust,no_run
//! use seaglass_data_io::csv::{read_csv_to_dataframe, read_csv_with_auto_detection};
//!
//! // Simple CSV reading
//! let csv_data = "name,age,city\nJohn,30,NYC\nJane,25,LA";
//! let df = read_csv_to_dataframe(csv_data).unwrap();
//!
//! // Auto-detection with format information
//! let (df, detection_result) = read_csv_with_auto_detection(csv_data).unwrap();
//! println!("Detected delimiter: {:?}", detection_result.separator_byte as char);
//! println!("Has header: {}", detection_result.has_header);
//! ```

pub mod config;
pub mod detection {
    pub use crate::delimited::detection::*;
}
pub mod parsing {
    pub use crate::delimited::parsing::*;
}
pub mod types {
    pub use crate::delimited::conversion::*;
    pub use crate::delimited::inference::*;
}

// Re-export the main types and functions for convenience
pub use crate::delimited::detection::*;
pub use config::{CsvCharacteristics, CsvConfig, CsvDetectionResult, FileSizeCategory};
pub use parsing::*;
pub use types::*;
