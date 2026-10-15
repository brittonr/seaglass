//! Functional core: bulk operation state types

#[derive(Clone, Debug, Default)]
pub struct BulkOperationState {
    pub collections: Vec<crate::rule_collection::RuleCollection>,
    pub library_stats: Option<crate::rule_collection::LibraryStats>,
    pub operation_status: Option<String>,
    pub dialog_state: DialogState,
    pub import_state: ImportState,
}

#[derive(Clone, Debug, Default)]
pub struct ImportState {
    pub file_content: String,
    pub file_name: String,
    pub preview: Option<crate::rule_export::ImportResult>,
}

#[derive(Clone, Debug, Default)]
pub enum DialogState {
    #[default]
    None,
    CreateCollection,
    ImportRules,
}

impl BulkOperationState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_collections(&mut self, collections: Vec<crate::rule_collection::RuleCollection>) {
        self.collections = collections;
    }

    pub fn set_status(&mut self, status: &str) {
        self.operation_status = Some(status.to_string());
    }

    pub fn set_error(&mut self, error: &str) {
        self.operation_status = Some(format!("❌ Error: {error}"));
    }

    pub fn clear_status(&mut self) {
        self.operation_status = None;
    }

    pub fn show_create_dialog(&mut self) {
        self.dialog_state = DialogState::CreateCollection;
    }

    pub fn show_import_dialog(&mut self) {
        self.dialog_state = DialogState::ImportRules;
    }

    pub fn hide_dialogs(&mut self) {
        self.dialog_state = DialogState::None;
    }
}
