//! Automerge key constants for RuleDocument schema.

// Top-level keys
pub const METADATA: &str = "metadata";
pub const GLOBAL_TAGS: &str = "global_tags";
pub const COLLECTIONS: &str = "collections";

// LibraryMetadata keys
pub const VERSION: &str = "version";
pub const CREATED_AT: &str = "created_at";
pub const UPDATED_AT: &str = "updated_at";
pub const OWNER: &str = "owner";

// RuleCollection keys
pub const ID: &str = "id";
pub const NAME: &str = "name";
pub const DESCRIPTION: &str = "description";
pub const TAGS: &str = "tags";
pub const CREATED_BY: &str = "created_by";
pub const VISIBILITY: &str = "visibility";
pub const SHARE_URL: &str = "share_url";
pub const RULE_ORDER: &str = "rule_order";
pub const SUBCOLLECTIONS: &str = "subcollections";
pub const CHECKSUM: &str = "checksum";
pub const CONTRIBUTORS: &str = "contributors";
pub const RULES: &str = "rules";

// Rule — stored as JSON string per-rule to avoid mapping every nested variant
pub const RULE_JSON: &str = "rule_json";
