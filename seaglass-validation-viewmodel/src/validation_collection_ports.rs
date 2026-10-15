//! Viewmodel-owned collection DTOs and ports for validation bulk UI.
//!
//! Functional core: DTOs and state transitions are pure. Shells provide a
//! `RuleCollectionPort` implementation for concrete storage/services.

use chrono::{DateTime, Utc};
use seaglass_validation_io::rule_export::ImportResult;
use std::collections::HashMap;

/// UI-facing collection summary.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleCollection {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub rule_count: usize,
}

/// UI-facing library statistics.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryStats {
    pub total_collections: usize,
    pub total_rules: usize,
    pub total_tags: usize,
    pub tag_usage: HashMap<String, usize>,
    pub recent_collections: Vec<String>,
}

/// Request for creating a rule collection at a caller-owned ID and timestamp.
#[derive(Debug, Clone, PartialEq)]
pub struct CreateRequest {
    pub name: String,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub created_by: Option<String>,
    pub collection_id: String,
    pub now: DateTime<Utc>,
}

/// Raw shell-owned facts for creating a collection request.
#[derive(Debug, Clone, PartialEq)]
pub struct CreateCollectionFacts {
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub created_by: Option<String>,
    pub collection_id: String,
    pub now: DateTime<Utc>,
}

/// Errors raised before a collection port is allowed to mutate state.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum CreateRequestBuildError {
    #[error("collection name is required")]
    NameRequired,

    #[error("collection id is required")]
    CollectionIdRequired,

    #[error("collection tag must not be empty")]
    EmptyTag,
}

/// Functional core: validate shell facts and build a collection request.
pub fn build_create_request(
    facts: CreateCollectionFacts,
) -> Result<CreateRequest, CreateRequestBuildError> {
    if facts.name.trim().is_empty() {
        return Err(CreateRequestBuildError::NameRequired);
    }
    if facts.collection_id.trim().is_empty() {
        return Err(CreateRequestBuildError::CollectionIdRequired);
    }
    if facts.tags.iter().any(|tag| tag.trim().is_empty()) {
        return Err(CreateRequestBuildError::EmptyTag);
    }

    let description = if facts.description.is_empty() {
        None
    } else {
        Some(facts.description)
    };

    Ok(CreateRequest {
        name: facts.name,
        description,
        tags: facts.tags,
        created_by: facts.created_by,
        collection_id: facts.collection_id,
        now: facts.now,
    })
}

/// Errors returned by a viewmodel collection port.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum RuleCollectionPortError {
    #[error("collection already exists: {0}")]
    DuplicateCollection(String),

    #[error("invalid collection name: {0}")]
    InvalidCollectionName(String),

    #[error("collection storage unavailable: {0}")]
    StorageUnavailable(String),

    #[error("collection operation failed: {0}")]
    OperationFailed(String),
}

/// Snapshot loaded from a collection owner port.
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionSnapshot {
    pub collections: Vec<RuleCollection>,
    pub library_stats: LibraryStats,
}

/// Narrow owner port consumed by validation bulk UI state.
pub trait RuleCollectionPort {
    fn create_collection_at(
        &mut self,
        request: CreateRequest,
    ) -> Result<String, RuleCollectionPortError>;

    fn collection_snapshot(&self) -> Result<CollectionSnapshot, RuleCollectionPortError>;
}

/// Functional core: bulk operation state types.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BulkOperationState {
    pub collections: Vec<RuleCollection>,
    pub library_stats: Option<LibraryStats>,
    pub operation_status: Option<String>,
    pub dialog_state: DialogState,
    pub import_state: ImportState,
}

/// Functional core: import form state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportState {
    pub file_content: String,
    pub file_name: String,
    pub preview: Option<ImportResult>,
}

/// Functional core: active bulk-operation dialog.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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

    pub fn set_collections(&mut self, collections: Vec<RuleCollection>) {
        self.collections = collections;
    }

    pub fn apply_snapshot(&mut self, snapshot: CollectionSnapshot) {
        self.collections = snapshot.collections;
        self.library_stats = Some(snapshot.library_stats);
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

pub fn refresh_collection_state<P: RuleCollectionPort>(
    port: &P,
    state: &mut BulkOperationState,
) -> Result<(), RuleCollectionPortError> {
    let snapshot = port.collection_snapshot()?;
    state.apply_snapshot(snapshot);
    Ok(())
}

pub fn create_collection_and_refresh<P: RuleCollectionPort>(
    port: &mut P,
    state: &mut BulkOperationState,
    request: CreateRequest,
) -> Result<String, RuleCollectionPortError> {
    let collection_id = port.create_collection_at(request)?;
    refresh_collection_state(port, state)?;
    state.set_status(&format!("Collection created: {collection_id}"));
    state.hide_dialogs();
    Ok(collection_id)
}

#[cfg(test)]
mod tests {
    use super::{
        build_create_request, create_collection_and_refresh, refresh_collection_state,
        BulkOperationState, CollectionSnapshot, CreateCollectionFacts, CreateRequest,
        CreateRequestBuildError, LibraryStats, RuleCollection, RuleCollectionPort,
        RuleCollectionPortError,
    };
    use chrono::{TimeZone, Utc};
    use std::collections::{HashMap, HashSet};

    const COLLECTION_ID: &str = "collection-1";
    const COLLECTION_NAME: &str = "Quality Rules";
    const DUPLICATE_NAME: &str = "Duplicate";
    const STORAGE_FAILURE: &str = "storage offline";
    const EMPTY_DESCRIPTION: &str = "";
    const EMPTY_COLLECTION_ID: &str = "";
    const EMPTY_TAG: &str = "";
    const TOTAL_TAGS: usize = 1;
    const EXPECTED_COLLECTION_COUNT: usize = 1;
    const TEST_YEAR: i32 = 2026;
    const TEST_MONTH: u32 = 1;
    const TEST_DAY: u32 = 2;
    const TEST_HOUR: u32 = 3;
    const TEST_MINUTE: u32 = 4;
    const TEST_SECOND: u32 = 5;

    #[test]
    fn refresh_collection_state_loads_snapshot_from_fake_port() {
        let port = FakePort::with_collection(COLLECTION_ID, COLLECTION_NAME);
        let mut state = BulkOperationState::new();

        refresh_collection_state(&port, &mut state).expect("fake port snapshot should load");

        assert_eq!(state.collections.len(), EXPECTED_COLLECTION_COUNT);
        assert_eq!(state.collections[0].id, COLLECTION_ID);
        assert_eq!(state.collections[0].name, COLLECTION_NAME);
        assert_eq!(
            state.library_stats.expect("stats should be set").total_tags,
            TOTAL_TAGS
        );
    }

    #[test]
    fn create_collection_and_refresh_updates_state_and_status() {
        let mut port = FakePort::default();
        let mut state = BulkOperationState::new();
        let request = create_request(COLLECTION_ID, COLLECTION_NAME);

        let created = create_collection_and_refresh(&mut port, &mut state, request)
            .expect("new collection should be created");

        assert_eq!(created, COLLECTION_ID);
        assert_eq!(state.collections.len(), EXPECTED_COLLECTION_COUNT);
        assert_eq!(state.dialog_state, super::DialogState::None);
        assert_eq!(
            state.operation_status.as_deref(),
            Some("Collection created: collection-1")
        );
    }

    #[test]
    fn duplicate_collection_returns_structured_error() {
        let mut port = FakePort::with_collection(COLLECTION_ID, DUPLICATE_NAME);
        let mut state = BulkOperationState::new();
        let request = create_request("collection-2", DUPLICATE_NAME);

        let error = create_collection_and_refresh(&mut port, &mut state, request)
            .expect_err("duplicate collection should fail");

        assert_eq!(
            error,
            RuleCollectionPortError::DuplicateCollection(DUPLICATE_NAME.to_string())
        );
        assert!(state.collections.is_empty());
    }

    #[test]
    fn unavailable_collection_storage_returns_structured_error() {
        let port = FakePort::unavailable();
        let mut state = BulkOperationState::new();

        let error = refresh_collection_state(&port, &mut state)
            .expect_err("unavailable storage should fail");

        assert_eq!(
            error,
            RuleCollectionPortError::StorageUnavailable(STORAGE_FAILURE.to_string())
        );
        assert!(state.library_stats.is_none());
    }

    #[test]
    fn build_create_request_normalizes_empty_description() {
        let facts = create_facts(
            COLLECTION_ID,
            COLLECTION_NAME,
            EMPTY_DESCRIPTION,
            vec!["quality"],
        );

        let request = build_create_request(facts).expect("valid facts should build request");

        assert_eq!(request.name, COLLECTION_NAME);
        assert!(request.description.is_none());
        assert_eq!(request.collection_id, COLLECTION_ID);
    }

    #[test]
    fn build_create_request_rejects_empty_name() {
        let facts = create_facts(COLLECTION_ID, "  ", EMPTY_DESCRIPTION, vec!["quality"]);

        let error = build_create_request(facts).expect_err("empty name should fail");

        assert_eq!(error, CreateRequestBuildError::NameRequired);
    }

    #[test]
    fn build_create_request_rejects_empty_collection_id() {
        let facts = create_facts(
            EMPTY_COLLECTION_ID,
            COLLECTION_NAME,
            EMPTY_DESCRIPTION,
            vec!["quality"],
        );

        let error = build_create_request(facts).expect_err("empty id should fail");

        assert_eq!(error, CreateRequestBuildError::CollectionIdRequired);
    }

    #[test]
    fn build_create_request_rejects_empty_tags() {
        let facts = create_facts(
            COLLECTION_ID,
            COLLECTION_NAME,
            EMPTY_DESCRIPTION,
            vec![EMPTY_TAG],
        );

        let error = build_create_request(facts).expect_err("empty tag should fail");

        assert_eq!(error, CreateRequestBuildError::EmptyTag);
    }

    #[derive(Default)]
    struct FakePort {
        collections: Vec<RuleCollection>,
        unavailable: bool,
    }

    impl FakePort {
        fn with_collection(id: &str, name: &str) -> Self {
            Self {
                collections: vec![RuleCollection {
                    id: id.to_string(),
                    name: name.to_string(),
                    description: Some("Owned by validation viewmodel".to_string()),
                    tags: vec!["quality".to_string()],
                    rule_count: 0,
                }],
                unavailable: false,
            }
        }

        fn unavailable() -> Self {
            Self {
                collections: Vec::new(),
                unavailable: true,
            }
        }

        fn stats(&self) -> LibraryStats {
            let mut unique_tags = HashSet::new();
            let mut tag_usage = HashMap::new();
            let mut total_rules = 0;
            for collection in &self.collections {
                total_rules += collection.rule_count;
                for tag in &collection.tags {
                    unique_tags.insert(tag.clone());
                    *tag_usage.entry(tag.clone()).or_insert(0) += 1;
                }
            }
            LibraryStats {
                total_collections: self.collections.len(),
                total_rules,
                total_tags: unique_tags.len(),
                tag_usage,
                recent_collections: self
                    .collections
                    .iter()
                    .map(|collection| collection.id.clone())
                    .collect(),
            }
        }
    }

    impl RuleCollectionPort for FakePort {
        fn create_collection_at(
            &mut self,
            request: CreateRequest,
        ) -> Result<String, RuleCollectionPortError> {
            if self.unavailable {
                return Err(RuleCollectionPortError::StorageUnavailable(
                    STORAGE_FAILURE.to_string(),
                ));
            }
            if request.name.trim().is_empty() {
                return Err(RuleCollectionPortError::InvalidCollectionName(request.name));
            }
            if self
                .collections
                .iter()
                .any(|collection| collection.name == request.name)
            {
                return Err(RuleCollectionPortError::DuplicateCollection(request.name));
            }
            let collection_id = request.collection_id;
            self.collections.push(RuleCollection {
                id: collection_id.clone(),
                name: request.name,
                description: request.description,
                tags: request.tags,
                rule_count: 0,
            });
            Ok(collection_id)
        }

        fn collection_snapshot(&self) -> Result<CollectionSnapshot, RuleCollectionPortError> {
            if self.unavailable {
                return Err(RuleCollectionPortError::StorageUnavailable(
                    STORAGE_FAILURE.to_string(),
                ));
            }
            Ok(CollectionSnapshot {
                collections: self.collections.clone(),
                library_stats: self.stats(),
            })
        }
    }

    fn create_request(id: &str, name: &str) -> CreateRequest {
        CreateRequest {
            name: name.to_string(),
            description: None,
            tags: vec!["quality".to_string()],
            created_by: None,
            collection_id: id.to_string(),
            now: test_time(),
        }
    }

    fn create_facts(
        id: &str,
        name: &str,
        description: &str,
        tags: Vec<&str>,
    ) -> CreateCollectionFacts {
        CreateCollectionFacts {
            name: name.to_string(),
            description: description.to_string(),
            tags: tags.into_iter().map(str::to_string).collect(),
            created_by: None,
            collection_id: id.to_string(),
            now: test_time(),
        }
    }

    fn test_time() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(
            TEST_YEAR,
            TEST_MONTH,
            TEST_DAY,
            TEST_HOUR,
            TEST_MINUTE,
            TEST_SECOND,
        )
        .unwrap()
    }
}
