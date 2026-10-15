//! Export service for validation rules
//!
//! Functional core + imperative shell: pure rule serialization with file I/O operations.

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

const DATA_QUALITY_DEPENDENCY_COUNT: usize = 1;
const CROSS_PIPELINE_DEPENDENCY_COUNT: usize = 4;
const METADATA_ESTIMATE_BYTES: usize = 500;
const DEPENDENCY_ESTIMATE_PER_RULE_BYTES: usize = 50;
const JSON_RULE_ESTIMATE_BYTES: usize = 250;
const YAML_RULE_ESTIMATE_BYTES: usize = 280;
const MARKDOWN_RULE_ESTIMATE_BYTES: usize = 200;
const NICKEL_RULE_ESTIMATE_BYTES: usize = 300;

/// Service for exporting validation rules
#[derive(Clone)]
pub struct ValidationRuleExportService {
    current_version: String,
}

/// Pure fact set for one collection in a bulk export operation.
#[derive(Clone, Debug, PartialEq)]
struct BulkExportPlanEntry {
    collection_name: String,
    file_path: String,
    options: crate::rule_export::ExportOptions,
}

/// Pure fact set that records deterministic bulk export order and target metadata.
#[derive(Clone, Debug, PartialEq)]
struct BulkExportPlan {
    entries: Vec<BulkExportPlanEntry>,
}

impl BulkExportPlan {
    fn written_file_paths(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| entry.file_path.clone())
            .collect()
    }
}

#[path = "writer/core.rs"]
mod core;
#[path = "writer/data.rs"]
mod data;
#[path = "writer/files.rs"]
mod files;
#[path = "writer/formats.rs"]
mod formats;
#[path = "writer/sizing.rs"]
mod sizing;

impl Default for ValidationRuleExportService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "writer/tests.rs"]
mod tests;
