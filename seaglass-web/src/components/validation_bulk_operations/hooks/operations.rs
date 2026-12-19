//! Main hook for bulk operations state management

use dioxus::prelude::*;
use seaglass_validation_core::advanced::AdvancedValidationRule;
use seaglass_validation_io::rule_export::{
    ExportFormat as RuleExportFormat, ExportOptions, ValidationRuleExportError,
    ValidationRuleExportService,
};
use seaglass_validation_viewmodel::validation_service_types::{
    build_create_request, create_collection_and_refresh, refresh_collection_state,
    BulkOperationState, CollectionSnapshot, CreateCollectionFacts, CreateRequest, LibraryStats,
    RuleCollection, RuleCollectionPort, RuleCollectionPortError,
};
use std::collections::HashMap;

const COLLECTION_ID_REQUIRED: &str = "collection id is required";
const EXPORT_FILENAME_PREFIX: &str = "validation_rules";
const EXPORT_TIMESTAMP_FORMAT: &str = "%Y%m%d_%H%M%S";
const INVALID_COLLECTION_NAME: &str = "Name cannot be empty";

#[derive(Default)]
struct WebRuleCollectionService {
    collections: Vec<RuleCollection>,
}

impl WebRuleCollectionService {
    fn new() -> Self {
        Self::default()
    }

    fn sorted_collections(&self) -> Vec<RuleCollection> {
        let mut collections = self.collections.clone();
        collections.sort_unstable_by(|left, right| {
            left.name
                .cmp(&right.name)
                .then_with(|| left.id.cmp(&right.id))
        });
        collections
    }

    fn library_stats(&self) -> LibraryStats {
        let mut tag_usage = HashMap::new();
        let total_rules = self
            .collections
            .iter()
            .map(|collection| collection.rule_count)
            .sum();
        for collection in &self.collections {
            for tag in &collection.tags {
                *tag_usage.entry(tag.clone()).or_insert(0) += 1;
            }
        }
        LibraryStats {
            total_collections: self.collections.len(),
            total_rules,
            total_tags: tag_usage.len(),
            tag_usage,
            recent_collections: self
                .collections
                .iter()
                .map(|collection| collection.id.clone())
                .collect(),
        }
    }
}

impl RuleCollectionPort for WebRuleCollectionService {
    fn create_collection_at(
        &mut self,
        request: CreateRequest,
    ) -> Result<String, RuleCollectionPortError> {
        let CreateRequest {
            name,
            description,
            tags,
            created_by: _created_by,
            collection_id,
            now: _now,
        } = request;
        if name.trim().is_empty() {
            return Err(RuleCollectionPortError::InvalidCollectionName(
                INVALID_COLLECTION_NAME.to_string(),
            ));
        }
        if collection_id.trim().is_empty() {
            return Err(RuleCollectionPortError::OperationFailed(
                COLLECTION_ID_REQUIRED.to_string(),
            ));
        }
        if self
            .collections
            .iter()
            .any(|collection| collection.name == name)
        {
            return Err(RuleCollectionPortError::DuplicateCollection(name));
        }
        debug_assert_ne!(name.trim().len(), 0);
        debug_assert_ne!(collection_id.trim().len(), 0);

        let created_id = collection_id.clone();
        self.collections.push(RuleCollection {
            id: collection_id,
            name,
            description,
            tags,
            rule_count: 0,
        });
        Ok(created_id)
    }

    fn collection_snapshot(&self) -> Result<CollectionSnapshot, RuleCollectionPortError> {
        Ok(CollectionSnapshot {
            collections: self.sorted_collections(),
            library_stats: self.library_stats(),
        })
    }
}

pub struct Hook {
    pub state: Signal<BulkOperationState>,
    pub download_rules: EventHandler<RuleExportFormat>,
    pub show_create_dialog: EventHandler<()>,
    pub show_import_dialog: EventHandler<()>,
    pub hide_dialogs: EventHandler<()>,
    pub create_collection: EventHandler<(String, String, Vec<String>)>,
}

/// Build the create-collection event handler
fn make_create_collection_handler(
    mut collection_service: Signal<WebRuleCollectionService>,
    mut state: Signal<BulkOperationState>,
) -> EventHandler<(String, String, Vec<String>)> {
    EventHandler::new(
        move |(name, description, tags): (String, String, Vec<String>)| {
            let request = match build_create_request(CreateCollectionFacts {
                name,
                description,
                tags,
                created_by: None,
                collection_id: crate::ids::validation_collection_id(),
                now: crate::time::command_timestamp(),
            }) {
                Ok(request) => request,
                Err(error) => {
                    state.write().set_error(&error.to_string());
                    return;
                }
            };
            debug_assert_ne!(request.name.trim().len(), 0);
            debug_assert!(request.tags.iter().all(|tag| !tag.trim().is_empty()));

            let result = {
                let mut service = collection_service.write();
                let mut state_ref = state.write();
                create_collection_and_refresh(&mut *service, &mut state_ref, request)
            };
            if let Err(error) = result {
                state.write().set_error(&error.to_string());
            }
        },
    )
}

fn export_options(format: RuleExportFormat, with_metadata: bool) -> ExportOptions {
    ExportOptions {
        format,
        include_metadata: with_metadata,
        include_dependencies: true,
        include_collections: true,
        pretty_print: true,
        compress: false,
        description: None,
        tags: Vec::new(),
        author: None,
        source: None,
    }
}

fn export_filename(format: RuleExportFormat, exported_at: chrono::DateTime<chrono::Utc>) -> String {
    format!(
        "{}_{}.{}",
        EXPORT_FILENAME_PREFIX,
        exported_at.format(EXPORT_TIMESTAMP_FORMAT),
        format.to_extension(),
    )
}

fn export_rules_text(
    service: &ValidationRuleExportService,
    rules: &[AdvancedValidationRule],
    options: &ExportOptions,
    exported_at: chrono::DateTime<chrono::Utc>,
) -> Result<String, ValidationRuleExportError> {
    service.export_rules_at(rules, options, exported_at)
}

fn export_rules_for_download(
    rules: &[AdvancedValidationRule],
    format: RuleExportFormat,
    with_metadata: bool,
    exported_at: chrono::DateTime<chrono::Utc>,
) -> Result<(), String> {
    let service = ValidationRuleExportService::new();
    let options = export_options(format, with_metadata);
    let content = export_rules_text(&service, rules, &options, exported_at)
        .map_err(|error| format!("Export failed: {error}"))?;
    let filename = export_filename(format, exported_at);
    crate::services::download_facade::download_text(
        crate::services::download_facade::DownloadRequest {
            filename: &filename,
            content: &content,
        },
    )
    .map_err(|error| format!("Download failed: {error}"))
}

pub fn use_collection_library(current_rules: Vec<AdvancedValidationRule>) -> Hook {
    debug_assert!(current_rules.len() <= current_rules.capacity());
    debug_assert!(current_rules.iter().all(|rule| !rule.id.is_empty()));

    let mut state = use_signal(BulkOperationState::new);
    let collection_service = use_signal(WebRuleCollectionService::new);

    use_effect(move || {
        let result = {
            let service = &*collection_service.read();
            let mut state_ref = state.write();
            refresh_collection_state(service, &mut state_ref)
        };
        if let Err(error) = result {
            state.write().set_error(&error.to_string());
        }
    });

    let download_rules = {
        let rules = current_rules.clone();
        EventHandler::new(move |format: RuleExportFormat| {
            let exported_at = crate::time::command_timestamp();
            match export_rules_for_download(&rules, format, true, exported_at) {
                Ok(()) => state.write().set_status("Export successful"),
                Err(error) => state.write().set_error(&error),
            }
        })
    };

    Hook {
        state,
        download_rules,
        show_create_dialog: EventHandler::new(move |_| state.write().show_create_dialog()),
        show_import_dialog: EventHandler::new(move |_| state.write().show_import_dialog()),
        hide_dialogs: EventHandler::new(move |_| state.write().hide_dialogs()),
        create_collection: make_create_collection_handler(collection_service, state),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        export_filename, export_options, export_rules_text, RuleExportFormat,
        ValidationRuleExportService, WebRuleCollectionService, COLLECTION_ID_REQUIRED,
    };
    use chrono::{TimeZone, Utc};
    use seaglass_validation_core::advanced::{
        AdvancedValidationRule, ExecutionContext, RuleCategory, Severity,
    };
    use seaglass_validation_io::rule_export::{ImportOptions, ValidationRuleExportError};
    use seaglass_validation_viewmodel::validation_service_types::{
        CreateRequest, RuleCollectionPort, RuleCollectionPortError,
    };

    const COLLECTION_ID: &str = "collection-valid";
    const COLLECTION_ID_ALPHA: &str = "collection-alpha";
    const COLLECTION_ID_BETA: &str = "collection-beta";
    const COLLECTION_NAME: &str = "Quality Rules";
    const COLLECTION_NAME_ALPHA: &str = "Alpha Rules";
    const COLLECTION_NAME_BETA: &str = "Beta Rules";
    const COLLECTION_TAG: &str = "quality";
    const COLLECTION_TAG_SHARED: &str = "shared";
    const EMPTY_COLLECTION_ID: &str = "";
    const EMPTY_RULE_COUNT: usize = 0;
    const EXPECTED_COLLECTIONS_AFTER_CREATE: usize = 1;
    const EXPECTED_SORTED_COLLECTIONS: usize = 2;
    const EXPECTED_TAG_COUNT: usize = 2;
    const RULE_ID: &str = "rule-valid";
    const RULE_NAME: &str = "Valid exported rule";
    const RULE_DESCRIPTION: &str = "Checks that owner-crate export works";
    const RULE_AUTHOR: &str = "web-test";
    const RULE_TAG: &str = "web";
    const RULE_NODE: &str = "node-a";
    const RULE_COLUMN: &str = "email";
    const INVALID_JSON: &str = "{not valid json";
    const UNSUPPORTED_EXTENSION: &str = "exe";
    const EXPECTED_RULE_COUNT: usize = 1;
    const TEST_YEAR: i32 = 2026;
    const TEST_MONTH: u32 = 6;
    const TEST_DAY: u32 = 20;
    const TEST_HOUR: u32 = 12;
    const TEST_MINUTE: u32 = 34;
    const TEST_SECOND: u32 = 56;

    fn fixed_time() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(
            TEST_YEAR,
            TEST_MONTH,
            TEST_DAY,
            TEST_HOUR,
            TEST_MINUTE,
            TEST_SECOND,
        )
        .single()
        .expect("test timestamp should be valid")
    }

    fn collection_request(id: &str, name: &str, tags: Vec<&str>) -> CreateRequest {
        CreateRequest {
            name: name.to_string(),
            description: None,
            tags: tags.into_iter().map(str::to_string).collect(),
            created_by: None,
            collection_id: id.to_string(),
            now: fixed_time(),
        }
    }

    fn rule_fixture() -> AdvancedValidationRule {
        let now = fixed_time();
        AdvancedValidationRule {
            id: RULE_ID.to_string(),
            name: RULE_NAME.to_string(),
            description: RULE_DESCRIPTION.to_string(),
            rule_type: RuleCategory::Schema,
            severity: Severity::Warning,
            enabled: true,
            created_at: now,
            updated_at: now,
            author: Some(RULE_AUTHOR.to_string()),
            tags: vec![RULE_TAG.to_string()],
            custom_expression: None,
            data_quality_rule: None,
            cross_pipeline_rule: None,
            applies_to_nodes: vec![RULE_NODE.to_string()],
            applies_to_columns: vec![RULE_COLUMN.to_string()],
            execution_context: ExecutionContext::PostExecution,
        }
    }

    #[test]
    fn web_collection_port_creates_sorted_snapshot_with_stats() {
        let mut service = WebRuleCollectionService::new();
        let beta_request = collection_request(
            COLLECTION_ID_BETA,
            COLLECTION_NAME_BETA,
            vec![COLLECTION_TAG_SHARED],
        );
        let alpha_request = collection_request(
            COLLECTION_ID_ALPHA,
            COLLECTION_NAME_ALPHA,
            vec![COLLECTION_TAG, COLLECTION_TAG_SHARED],
        );

        let beta_id = service
            .create_collection_at(beta_request)
            .expect("valid beta collection should be created");
        let alpha_id = service
            .create_collection_at(alpha_request)
            .expect("valid alpha collection should be created");
        let snapshot = service
            .collection_snapshot()
            .expect("in-memory collection snapshot should load");

        assert_eq!(beta_id, COLLECTION_ID_BETA);
        assert_eq!(alpha_id, COLLECTION_ID_ALPHA);
        assert_eq!(snapshot.collections.len(), EXPECTED_SORTED_COLLECTIONS);
        assert_eq!(snapshot.collections[0].name, COLLECTION_NAME_ALPHA);
        assert_eq!(snapshot.collections[1].name, COLLECTION_NAME_BETA);
        assert_eq!(
            snapshot.library_stats.total_collections,
            EXPECTED_SORTED_COLLECTIONS,
        );
        assert_eq!(snapshot.library_stats.total_rules, EMPTY_RULE_COUNT);
        assert_eq!(snapshot.library_stats.total_tags, EXPECTED_TAG_COUNT);
        assert_eq!(
            snapshot.library_stats.tag_usage.get(COLLECTION_TAG_SHARED),
            Some(&EXPECTED_SORTED_COLLECTIONS),
        );
    }

    #[test]
    fn web_collection_port_rejects_duplicate_names_without_mutating() {
        let mut service = WebRuleCollectionService::new();
        let request = collection_request(COLLECTION_ID, COLLECTION_NAME, vec![COLLECTION_TAG]);
        service
            .create_collection_at(request.clone())
            .expect("initial collection should be created");

        let error = service
            .create_collection_at(request)
            .expect_err("duplicate collection name should fail");
        let snapshot = service
            .collection_snapshot()
            .expect("snapshot should still load after duplicate failure");

        assert_eq!(
            error,
            RuleCollectionPortError::DuplicateCollection(COLLECTION_NAME.to_string()),
        );
        assert_eq!(
            snapshot.collections.len(),
            EXPECTED_COLLECTIONS_AFTER_CREATE,
        );
    }

    #[test]
    fn web_collection_port_rejects_empty_id_without_mutating() {
        let mut service = WebRuleCollectionService::new();
        let request =
            collection_request(EMPTY_COLLECTION_ID, COLLECTION_NAME, vec![COLLECTION_TAG]);

        let error = service
            .create_collection_at(request)
            .expect_err("empty collection id should fail");
        let snapshot = service
            .collection_snapshot()
            .expect("snapshot should still load after malformed request");

        assert_eq!(
            error,
            RuleCollectionPortError::OperationFailed(COLLECTION_ID_REQUIRED.to_string()),
        );
        assert_eq!(snapshot.collections.len(), 0);
    }

    #[test]
    fn owner_io_export_renders_json_rules_for_download_core() {
        let service = ValidationRuleExportService::new();
        let rules = vec![rule_fixture()];
        let options = export_options(RuleExportFormat::Json, true);

        let content = export_rules_text(&service, &rules, &options, fixed_time())
            .expect("owner IO export should render JSON");
        let payload: serde_json::Value =
            serde_json::from_str(&content).expect("exported content should be valid JSON");
        let exported_rules = payload["rules"]
            .as_array()
            .expect("rules should be exported as an array");

        assert_eq!(exported_rules.len(), EXPECTED_RULE_COUNT);
        assert_eq!(exported_rules[0]["id"], serde_json::json!(RULE_ID));
        assert_eq!(
            payload["metadata"]["rule_count"],
            serde_json::json!(EXPECTED_RULE_COUNT)
        );
        assert_eq!(
            export_filename(RuleExportFormat::Json, fixed_time()),
            "validation_rules_20260620_123456.json"
        );
    }

    #[test]
    fn owner_io_import_rejects_malformed_json_with_structured_error() {
        let service = ValidationRuleExportService::new();
        let options = ImportOptions::default();

        let error = service
            .import_rules_at(
                INVALID_JSON,
                RuleExportFormat::Json,
                &options,
                &[],
                fixed_time(),
            )
            .expect_err("malformed JSON import should fail");

        assert!(matches!(
            error,
            ValidationRuleExportError::Deserialization(_)
        ));
    }

    #[test]
    fn owner_io_format_rejects_unsupported_extension() {
        let error = RuleExportFormat::from_extension(UNSUPPORTED_EXTENSION)
            .expect_err("unsupported extension should fail");

        assert!(matches!(
            error,
            ValidationRuleExportError::UnsupportedFormat(message)
                if message.contains(UNSUPPORTED_EXTENSION)
        ));
    }
}
