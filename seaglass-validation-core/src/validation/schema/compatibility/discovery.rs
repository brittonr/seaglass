//! Discovered schema facts.

/// Validation-owned column schema fact.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiscoveryColumn {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
}

/// Validation-owned table schema fact.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiscoveryTableSchema {
    pub schema_fingerprint: Option<String>,
    pub columns: Vec<DiscoveryColumn>,
}

pub(super) const COMPATIBLE_MESSAGE: &str =
    "Connection schema compatibility was proven from current facts";
pub(super) const ANY_TABLE_MESSAGE: &str = "Target accepts any table schema";
pub(super) const SOURCE_UNKNOWN_MESSAGE: &str = "Source schema facts are unavailable";
pub(super) const SOURCE_STALE_MESSAGE: &str = "Source schema facts are stale";
pub(super) const TARGET_UNKNOWN_MESSAGE: &str = "Target schema requirements are unavailable";
pub(super) const MALFORMED_SOURCE_MESSAGE: &str = "Source schema facts are malformed";
pub(super) const MALFORMED_TARGET_MESSAGE: &str = "Target schema requirements are malformed";
pub(super) const MALFORMED_JOIN_KEY_MESSAGE: &str = "Join-key schema requirements are malformed";
pub(super) const MISSING_REQUIRED_COLUMN_MESSAGE: &str =
    "Required column is missing from source schema";
pub(super) const REQUIRED_TYPE_MISMATCH_MESSAGE: &str =
    "Required column type does not match source schema";
pub(super) const MISSING_JOIN_KEY_MESSAGE: &str = "Required join key is missing from source schema";
pub(super) const JOIN_KEY_TYPE_MISMATCH_MESSAGE: &str =
    "Join-key type does not match source schema";
pub(super) const BLOCKED_PREFIX: &str = "Schema compatibility blocked connection";
pub(super) const DIAGNOSTIC_PREFIX: &str = "Schema compatibility diagnostic";

/// Compatibility outcome severity for a candidate connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SchemaCompatibilityStatus {
    /// Current facts prove the connection is schema-compatible.
    Compatible,
    /// Facts are usable but should be surfaced before mutation/execution.
    Warning,
    /// Current facts are unavailable or malformed, so compatibility is unproven.
    Unknown,
    /// Current facts prove the connection cannot satisfy target requirements.
    Incompatible,
}

/// Stable reason code for a schema compatibility decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SchemaCompatibilityReasonCode {
    /// Current facts prove compatibility.
    ProvenCompatible,
    /// The target explicitly accepts any table schema.
    AnyTableAccepted,
    /// The source schema facts are unavailable.
    SourceSchemaUnknown,
    /// The source schema facts are stale.
    SourceSchemaStale,
    /// The target requirements are unavailable.
    TargetRequirementsUnknown,
    /// The source schema fact payload is malformed.
    MalformedSourceSchema,
    /// The target required-column payload is malformed.
    MalformedTargetSchema,
    /// The target join-key payload is malformed.
    MalformedJoinKey,
    /// A required target column is absent from the source schema.
    MissingRequiredColumn,
    /// A required target column exists but has a different logical type.
    RequiredColumnTypeMismatch,
    /// A required join key is absent from the source schema.
    MissingJoinKey,
    /// A required join key exists but has a different logical type.
    JoinKeyTypeMismatch,
}

/// One structured reason behind a schema compatibility decision.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SchemaCompatibilityReason {
    /// Stable machine-readable code.
    pub code: SchemaCompatibilityReasonCode,
    /// Column or join-key name when the reason is column-scoped.
    pub column: Option<String>,
    /// Required logical type when the reason is type-scoped.
    pub expected_type: Option<String>,
    /// Available logical type when the reason is type-scoped.
    pub actual_type: Option<String>,
}

pub(super) struct TypeMismatchFacts<'a> {
    pub(super) code: SchemaCompatibilityReasonCode,
    pub(super) column: &'a str,
    pub(super) expected_type: &'a str,
    pub(super) actual_type: &'a str,
}

impl SchemaCompatibilityReason {
    pub(super) fn new(code: SchemaCompatibilityReasonCode) -> Self {
        Self {
            code,
            column: None,
            expected_type: None,
            actual_type: None,
        }
    }

    pub(super) fn for_column(code: SchemaCompatibilityReasonCode, column: &str) -> Self {
        Self {
            code,
            column: Some(column.to_string()),
            expected_type: None,
            actual_type: None,
        }
    }

    pub(super) fn for_type_mismatch(facts: TypeMismatchFacts<'_>) -> Self {
        Self {
            code: facts.code,
            column: Some(facts.column.to_string()),
            expected_type: Some(facts.expected_type.to_string()),
            actual_type: Some(facts.actual_type.to_string()),
        }
    }
}

/// Source schema fact freshness state supplied by a shell or schema index.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TableSchemaFact {
    /// Current facts for the source output.
    Current(DiscoveryTableSchema),
    /// Stale facts that can be shown as advisory only.
    Stale(DiscoveryTableSchema),
    /// Missing facts; compatibility must remain unproven.
    Unknown { reason: String },
}

impl TableSchemaFact {
    /// Build a current source schema fact.
    pub fn current(schema: DiscoveryTableSchema) -> Self {
        Self::Current(schema)
    }

    /// Build a stale source schema fact.
    pub fn stale(schema: DiscoveryTableSchema) -> Self {
        Self::Stale(schema)
    }

    /// Build an unknown source schema fact.
    pub fn unknown(reason: impl Into<String>) -> Self {
        Self::Unknown {
            reason: reason.into(),
        }
    }
}
