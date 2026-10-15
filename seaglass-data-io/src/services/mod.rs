//! File I/O services: import, export, content parsing, CSV configuration.

pub mod operations;

pub mod file {
    pub mod operations {
        pub use crate::services::operations::*;
    }
}

pub mod file_operations {
    pub use crate::services::operations::*;
}

pub use operations::{CsvProcessingConfig, FileFormat, FileInfo, FileService};
