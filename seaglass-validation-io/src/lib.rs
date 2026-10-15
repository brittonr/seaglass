#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Validation rule import/export and format conversion for Seaglass.
//!
//! Owns JSON/CSV/YAML/Markdown/Nickel converters, export/import services,
//! and native/WASM download shells.

pub mod file_download;
#[path = "report/adapter.rs"]
pub mod sink;
pub mod rule_export;
pub mod validation_export;

/// Rule import owner module.
pub mod import_owner {
    pub use crate::rule_export::import_service::*;
    pub use crate::rule_export::{ImportOptions, ImportResult};
}

/// Rule export owner module.
pub mod export_owner {
    pub use crate::rule_export::export_service::*;
    pub use crate::rule_export::{ExportFormat, ExportOptions, ValidationRuleExportError};
}

/// Validation report export owner module.
pub mod report_owner {
    pub use crate::sink::*;
    pub use crate::validation_export::*;
}

/// Rule format converter owner module.
pub mod converter_owner {
    pub use crate::rule_export::format_converters::*;
}

/// Download shell owner module.
pub mod download_owner {
    pub use crate::file_download::*;
}

pub use file_download::{FileDownloadError, FileDownloadService};
pub use rule_export::{
    ExportFormat, ExportOptions, ExportService, ImportOptions, ImportResult, ImportService,
    ValidationRuleExportError, ValidationRuleExportService,
};

#[cfg(test)]
mod owner_module_tests {
    use super::report_owner;

    #[test]
    fn report_owner_module_detects_json_extension() {
        let format = report_owner::ExportFormat::from_extension("json")
            .expect("JSON report extension should be accepted");

        assert_eq!(format, report_owner::ExportFormat::Json);
    }

    #[test]
    fn report_owner_module_rejects_unknown_extension() {
        let result = report_owner::ExportFormat::from_extension("unknown");

        assert!(result.is_err());
    }
}
