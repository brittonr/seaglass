#[derive(thiserror::Error, Debug)]
pub enum RuleCollectionError {
    #[error("Collection not found: {0}")]
    CollectionNotFound(String),

    #[error("Collection already exists: {0}")]
    CollectionAlreadyExists(String),

    #[error("Rule not found in collection: {rule_id} in {collection_id}")]
    RuleNotFound {
        rule_id: String,
        collection_id: String,
    },

    #[error("Invalid collection name: {0}")]
    InvalidCollectionName(String),

    #[error("Export error: {0}")]
    ExportError(String),

    #[error("Import error: {0}")]
    ImportError(String),

    #[error("Validation error: {0}")]
    ValidationError(String),

    #[error("Storage error: {0}")]
    StorageError(String),
}

/// A collection of validation rules with metadata
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct RuleCollection {
    /// Unique identifier for the collection
    pub id: String,

    /// Human-readable name
    pub name: String,

    /// Optional description
    pub description: Option<String>,

    /// Tags for categorization
    pub tags: Vec<String>,

    /// Rules in this collection
    pub rules: Vec<crate::advanced::AdvancedValidationRule>,

    /// Creation metadata
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub created_by: Option<String>,

    /// Collection visibility and sharing
    pub visibility: CollectionVisibility,
    pub share_url: Option<String>,

    /// Rule organization within collection
    pub rule_order: Vec<String>, // rule_ids in display order
    pub subcollections: Vec<String>, // nested collection ids

    /// Collaboration metadata
    pub version: String,
    pub checksum: Option<String>,
    pub contributors: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub enum CollectionVisibility {
    Private,      // Only creator can see
    Team,         // Team members can see
    Organization, // Organization members can see
    Public,       // Anyone can see (read-only)
}

/// Request for creating a rule collection with caller-owned ID and timestamp.
#[derive(Debug, Clone)]
pub struct CreateRequest {
    pub name: String,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub created_by: Option<String>,
    pub collection_id: String,
    pub now: chrono::DateTime<chrono::Utc>,
}

/// Request for batch-importing rule files.
#[derive(Debug, Clone)]
pub struct BatchImportRequest<'a> {
    pub operation_id: &'a str,
    pub file_paths: &'a [String],
    pub created_collection_ids: &'a [String],
    pub import_options: &'a crate::rule_export::ImportOptions,
    pub create_collections: bool,
    pub imported_at: chrono::DateTime<chrono::Utc>,
}

struct ImportWithCollectionRequest {
    file_path: String,
    created_collection_id: Option<String>,
    collection_name: String,
    import_result: crate::rule_export::ImportResult,
    imported_rules: Vec<crate::advanced::AdvancedValidationRule>,
    imported_at: chrono::DateTime<chrono::Utc>,
}

/// Request for updating individually settable collection metadata.
#[derive(Debug, Clone)]
pub struct UpdateRequest<'a> {
    pub collection_id: &'a str,
    pub name: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub visibility: Option<CollectionVisibility>,
    pub now: chrono::DateTime<chrono::Utc>,
}

/// Request for creating a collection and adding rules in one operation.
#[derive(Debug, Clone)]
pub struct CreateWithRulesRequest {
    pub collection_id: String,
    pub name: String,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub rules: Vec<crate::advanced::AdvancedValidationRule>,
    pub now: chrono::DateTime<chrono::Utc>,
}

/// Library containing multiple rule collections
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RuleLibrary {
    /// Library metadata
    pub metadata: LibraryMetadata,

    /// All collections in the library
    pub collections: std::collections::HashMap<String, RuleCollection>,

    /// Global tags across all collections
    pub global_tags: Vec<String>,

    /// Library-wide search indices
    pub search_index: std::collections::HashMap<String, Vec<String>>, // term -> collection_ids

    /// Recently accessed collections
    pub recent_collections: Vec<String>, // collection_ids in order
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LibraryMetadata {
    pub version: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub owner: Option<String>,
    pub total_collections: usize,
    pub total_rules: usize,
}

/// Batch operation for multiple collections
#[derive(Debug, Clone)]
pub struct BatchOperation {
    pub operation_id: String,
    pub operation_type: BatchOperationType,
    pub collections: Vec<String>, // collection ids
    pub options: BatchOptions,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchOperationType {
    Export,
    Import,
    Delete,
    Share,
    Tag,
    Move,
}

#[derive(Debug, Clone)]
pub struct BatchOptions {
    pub export_format: Option<crate::rule_export::ExportFormat>,
    pub export_options: Option<crate::rule_export::ExportOptions>,
    pub import_options: Option<crate::rule_export::ImportOptions>,
    pub target_tags: Vec<String>,
    pub target_visibility: Option<CollectionVisibility>,
    pub dry_run: bool,
}

/// Result of batch operations
#[derive(Debug, Clone)]
pub struct BatchResult {
    pub operation_id: String,
    pub success: bool,
    pub processed_count: usize,
    pub failed_count: usize,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub results: Vec<BatchItemResult>,
}

#[derive(Debug, Clone)]
pub struct BatchItemResult {
    pub collection_id: String,
    pub collection_name: String,
    pub success: bool,
    pub error: Option<String>,
    pub output_path: Option<String>, // for exports
    pub import_result: Option<crate::rule_export::ImportResult>, // for imports
}

/// Service for managing rule collections and libraries
pub struct RuleCollectionService {
    library: RuleLibrary,
    export_service: crate::rule_export::ValidationRuleExportService,
}
