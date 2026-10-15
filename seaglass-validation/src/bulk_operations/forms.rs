//! Functional core: dialog state types for bulk operations

#[derive(Clone, Debug, Default)]
pub struct CreateCollectionDialogState {
    pub name: String,
    pub description: String,
    pub tags: String,
}

#[derive(Clone, Debug)]
pub struct ImportDialogState {
    pub format: crate::rule_export::ExportFormat,
    pub merge_strategy: crate::rule_export::MergeStrategy,
}

impl Default for ImportDialogState {
    fn default() -> Self {
        Self {
            format: crate::rule_export::ExportFormat::Nickel,
            merge_strategy: crate::rule_export::MergeStrategy::Merge,
        }
    }
}
