//! Compatibility requests, decisions, and policies.

/// Target-side column and join-key requirements.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub struct ConnectionSchemaRequirement {
    /// Columns that must exist with matching logical types.
    pub required_columns: Vec<super::DiscoveryColumn>,
    /// Join keys that must exist with matching logical types.
    pub join_keys: Vec<super::DiscoveryColumn>,
}

impl ConnectionSchemaRequirement {
    /// Build explicit target requirements.
    pub fn new(
        required_columns: Vec<super::DiscoveryColumn>,
        join_keys: Vec<super::DiscoveryColumn>,
    ) -> Self {
        Self {
            required_columns,
            join_keys,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.required_columns.is_empty() && self.join_keys.is_empty()
    }
}

/// Target schema requirements supplied by a command/preflight boundary.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TargetSchemaRequirement {
    /// The target explicitly accepts any table.
    AnyTable,
    /// The target has explicit required columns and/or join keys.
    Known(ConnectionSchemaRequirement),
    /// Requirements are unavailable; compatibility must remain unproven.
    Unknown { reason: String },
}

impl TargetSchemaRequirement {
    /// Build explicit target requirements.
    pub fn known(requirement: ConnectionSchemaRequirement) -> Self {
        Self::Known(requirement)
    }

    /// Build an unknown target requirement fact.
    pub fn unknown(reason: impl Into<String>) -> Self {
        Self::Unknown {
            reason: reason.into(),
        }
    }
}

/// Complete pure request for connection schema compatibility.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ConnectionSchemaCompatibilityRequest {
    /// Source output schema facts.
    pub source_schema: super::TableSchemaFact,
    /// Target required schema facts.
    pub target_requirement: TargetSchemaRequirement,
}

impl ConnectionSchemaCompatibilityRequest {
    /// Build a compatibility request from explicit facts.
    pub fn new(
        source_schema: super::TableSchemaFact,
        target_requirement: TargetSchemaRequirement,
    ) -> Self {
        Self {
            source_schema,
            target_requirement,
        }
    }
}

/// Deterministic compatibility decision.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SchemaCompatibilityDecision {
    /// Highest-severity status derived from all reasons.
    pub status: super::SchemaCompatibilityStatus,
    /// Ordered reason list. Compatible decisions still carry a positive reason.
    pub reasons: Vec<super::SchemaCompatibilityReason>,
}

impl SchemaCompatibilityDecision {
    pub(super) fn from_reasons(mut reasons: Vec<super::SchemaCompatibilityReason>) -> Self {
        if reasons.is_empty() {
            reasons.push(super::SchemaCompatibilityReason::new(
                super::SchemaCompatibilityReasonCode::ProvenCompatible,
            ));
        }
        let status = super::policy::status_for_reasons(&reasons);
        Self { status, reasons }
    }

    /// Returns true only when current facts prove compatibility.
    pub fn is_proven_compatible(&self) -> bool {
        self.status == super::SchemaCompatibilityStatus::Compatible
    }
}

/// Policy disposition for a non-compatible decision at a mutation boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SchemaCompatibilityDisposition {
    /// Allow mutation without requiring a diagnostic.
    Allow,
    /// Allow mutation but require callers to surface diagnostics.
    Surface,
    /// Reject mutation before state changes.
    Block,
}

/// Explicit policy for connection or execution preflight boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SchemaCompatibilityPolicy {
    /// How warning decisions are handled.
    pub warning: SchemaCompatibilityDisposition,
    /// How unknown decisions are handled.
    pub unknown: SchemaCompatibilityDisposition,
    /// How incompatible decisions are handled.
    pub incompatible: SchemaCompatibilityDisposition,
}

impl SchemaCompatibilityPolicy {
    /// Default command policy: block proven incompatibility and surface unknown/warning facts.
    pub const fn block_incompatible() -> Self {
        Self {
            warning: SchemaCompatibilityDisposition::Surface,
            unknown: SchemaCompatibilityDisposition::Surface,
            incompatible: SchemaCompatibilityDisposition::Block,
        }
    }

    /// Strict policy for execution preflight or opted-in commands.
    pub const fn strict() -> Self {
        Self {
            warning: SchemaCompatibilityDisposition::Block,
            unknown: SchemaCompatibilityDisposition::Block,
            incompatible: SchemaCompatibilityDisposition::Block,
        }
    }

    /// Advisory policy for migrations or exploratory flows.
    pub const fn advisory() -> Self {
        Self {
            warning: SchemaCompatibilityDisposition::Surface,
            unknown: SchemaCompatibilityDisposition::Surface,
            incompatible: SchemaCompatibilityDisposition::Surface,
        }
    }
}

impl Default for SchemaCompatibilityPolicy {
    fn default() -> Self {
        Self::block_incompatible()
    }
}

/// Preflight result for a mutation or execution boundary.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SchemaCompatibilityPreflight {
    /// Whether the caller may mutate durable/runtime state.
    pub allows_mutation: bool,
    /// Whether the caller must surface diagnostics before or with the operation.
    pub requires_diagnostic: bool,
    /// Decision that was evaluated.
    pub decision: SchemaCompatibilityDecision,
    /// Stable summary for errors, logs, or UI handoff.
    pub message: String,
}
