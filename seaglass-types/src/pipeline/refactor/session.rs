//! Structured records for behavior-affecting pipeline graph refactors.
//!
//! Refactor sessions are durable data records, not mutation engines. Shells and
//! graph-editing services construct these records while applying edits so UI,
//! validation, provenance, and transcript tools can distinguish migrated
//! references from unresolved work. The records are intentionally pure: callers
//! supply stable IDs, fingerprints, and reference paths instead of this module
//! reading time, randomness, files, or runtime graph state.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Schema version for durable refactor-session records.
pub const REFACTOR_SESSION_SCHEMA_VERSION: u32 = 1;

/// A behavior-affecting pipeline graph refactor and its migration result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefactorSessionRecord {
    /// Stable caller-owned session identifier.
    pub session_id: String,
    /// Durable record schema version.
    pub schema_version: u32,
    /// Refactor requested by the caller.
    pub kind: RefactorSessionKind,
    /// Nodes and durable references considered in scope.
    pub scope: RefactorScope,
    /// Structured graph edits applied during the session.
    pub operations: Vec<RefactorOperation>,
    /// References migrated successfully by structured metadata.
    pub migrated_references: Vec<RefactorReferenceMigration>,
    /// References that could not be updated automatically.
    pub unresolved_references: Vec<UnresolvedRefactorReference>,
    /// Notes explaining compatibility or partial-runnability decisions.
    pub compatibility_notes: Vec<CompatibilityNote>,
}

impl RefactorSessionRecord {
    /// Create a session record for a rename-column refactor.
    pub fn rename_column(
        session_id: impl Into<String>,
        node_id: impl Into<String>,
        from_column: impl Into<String>,
        to_column: impl Into<String>,
    ) -> Self {
        Self::new(
            session_id,
            RefactorSessionKind::RenameColumn {
                node_id: node_id.into(),
                from_column: from_column.into(),
                to_column: to_column.into(),
            },
        )
    }

    /// Create a session record for replacing a transformation implementation.
    pub fn replace_transformation(
        session_id: impl Into<String>,
        node_id: impl Into<String>,
        transformation_index: u32,
        from_type: impl Into<String>,
        to_type: impl Into<String>,
    ) -> Self {
        Self::new(
            session_id,
            RefactorSessionKind::ReplaceTransformation {
                node_id: node_id.into(),
                transformation_index,
                from_type: from_type.into(),
                to_type: to_type.into(),
            },
        )
    }

    /// Create a session record for splitting one node into replacement nodes.
    pub fn split_node(
        session_id: impl Into<String>,
        source_node_id: impl Into<String>,
        replacement_node_ids: Vec<String>,
    ) -> Self {
        Self::new(
            session_id,
            RefactorSessionKind::SplitNode {
                source_node_id: source_node_id.into(),
                replacement_node_ids,
            },
        )
    }

    /// Create a session record for moving or rewriting a validation rule.
    pub fn validation_rule_migration(
        session_id: impl Into<String>,
        from_node_id: impl Into<String>,
        to_node_id: impl Into<String>,
        rule_index: u32,
    ) -> Self {
        Self::new(
            session_id,
            RefactorSessionKind::ValidationRuleMigration {
                from_node_id: from_node_id.into(),
                to_node_id: to_node_id.into(),
                rule_index,
            },
        )
    }

    /// Return true when every reference in the considered scope was resolved.
    pub fn is_complete(&self) -> bool {
        self.unresolved_references.is_empty()
    }

    /// Return sorted affected node IDs for deterministic UI and receipt output.
    pub fn affected_node_ids(&self) -> Vec<&str> {
        let mut node_ids = BTreeSet::new();
        for node_id in &self.scope.affected_node_ids {
            node_ids.insert(node_id.as_str());
        }
        for operation in &self.operations {
            operation.collect_node_ids(&mut node_ids);
        }
        for migration in &self.migrated_references {
            node_ids.insert(migration.reference.node_id.as_str());
        }
        for unresolved in &self.unresolved_references {
            node_ids.insert(unresolved.reference.node_id.as_str());
        }
        node_ids.into_iter().collect()
    }

    /// Return node IDs whose execution path must be blocked until unresolved references are fixed.
    pub fn blocked_node_ids(&self) -> Vec<&str> {
        let mut node_ids = BTreeSet::new();
        for unresolved in &self.unresolved_references {
            node_ids.insert(unresolved.reference.node_id.as_str());
        }
        node_ids.into_iter().collect()
    }

    /// Return display-ready diagnostics for validation and UI surfaces.
    pub fn diagnostics(&self) -> Vec<RefactorDiagnostic> {
        let mut diagnostics = Vec::new();
        for unresolved in &self.unresolved_references {
            diagnostics.push(RefactorDiagnostic::from_unresolved(unresolved));
        }
        for note in &self.compatibility_notes {
            diagnostics.push(RefactorDiagnostic::from_compatibility_note(note));
        }
        diagnostics.sort_by(|left, right| left.sort_key().cmp(&right.sort_key()));
        diagnostics
    }

    /// Return the execution disposition for one node after this refactor session.
    pub fn node_execution_disposition(&self, node_id: &str) -> RefactorExecutionDisposition {
        if self
            .unresolved_references
            .iter()
            .any(|unresolved| unresolved.reference.node_id == node_id)
        {
            return RefactorExecutionDisposition::BlockedByUnresolvedReference;
        }
        if self.affected_node_ids().contains(&node_id) {
            return RefactorExecutionDisposition::RunnableWithRefactorDiagnostics;
        }
        RefactorExecutionDisposition::RunnableUnaffected
    }

    /// Return sorted candidate nodes that are neither affected nor blocked by this refactor session.
    pub fn runnable_unaffected_node_ids(&self, candidate_node_ids: &[String]) -> Vec<String> {
        let affected: BTreeSet<&str> = self.affected_node_ids().into_iter().collect();
        let blocked: BTreeSet<&str> = self.blocked_node_ids().into_iter().collect();
        let mut runnable = BTreeSet::new();
        for node_id in candidate_node_ids {
            let node_id = node_id.as_str();
            if !affected.contains(node_id) && !blocked.contains(node_id) {
                runnable.insert(node_id.to_string());
            }
        }
        runnable.into_iter().collect()
    }

    /// Validate that the record has enough structure for durable diagnostics.
    pub fn validate(&self) -> Result<(), RefactorSessionRecordError> {
        if self.session_id.trim().is_empty() {
            return Err(RefactorSessionRecordError::MissingSessionId);
        }
        if self.schema_version != REFACTOR_SESSION_SCHEMA_VERSION {
            return Err(RefactorSessionRecordError::UnsupportedSchemaVersion {
                actual: self.schema_version,
            });
        }
        self.kind.validate()?;
        if self.scope.affected_node_ids.is_empty() {
            return Err(RefactorSessionRecordError::EmptyScope);
        }
        for reference in &self.migrated_references {
            reference.validate()?;
        }
        for reference in &self.unresolved_references {
            reference.validate()?;
        }
        Ok(())
    }

    fn new(session_id: impl Into<String>, kind: RefactorSessionKind) -> Self {
        let scope = RefactorScope {
            affected_node_ids: kind.primary_node_ids(),
            affected_reference_kinds: kind.default_reference_kinds(),
        };
        Self {
            session_id: session_id.into(),
            schema_version: REFACTOR_SESSION_SCHEMA_VERSION,
            kind,
            scope,
            operations: Vec::new(),
            migrated_references: Vec::new(),
            unresolved_references: Vec::new(),
            compatibility_notes: Vec::new(),
        }
    }
}

/// Refactor variants that currently need first-class durable records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RefactorSessionKind {
    /// Rename a column and migrate compatible dependent references.
    RenameColumn {
        /// Node whose output/schema introduced the source column.
        node_id: String,
        /// Column name before refactoring.
        from_column: String,
        /// Column name after refactoring.
        to_column: String,
    },
    /// Replace one transformation while preserving/migrating references.
    ReplaceTransformation {
        /// Node containing the transformation.
        node_id: String,
        /// Durable transformation index within the node.
        transformation_index: u32,
        /// Transformation type before replacement.
        from_type: String,
        /// Transformation type after replacement.
        to_type: String,
    },
    /// Split one node into multiple replacement nodes.
    SplitNode {
        /// Original node being split.
        source_node_id: String,
        /// Replacement nodes created by the split.
        replacement_node_ids: Vec<String>,
    },
    /// Move or rewrite a validation rule and migrate references to it.
    ValidationRuleMigration {
        /// Node that owned the rule before migration.
        from_node_id: String,
        /// Node that owns the rule after migration.
        to_node_id: String,
        /// Durable validation-rule index before migration.
        rule_index: u32,
    },
}

impl RefactorSessionKind {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "session identity collection allocates and clones owned node IDs"
        )
    )]
    fn primary_node_ids(&self) -> Vec<String> {
        match self {
            Self::RenameColumn { node_id, .. } | Self::ReplaceTransformation { node_id, .. } => {
                vec![node_id.clone()]
            }
            Self::SplitNode {
                source_node_id,
                replacement_node_ids,
            } => {
                let mut node_ids = vec![source_node_id.clone()];
                node_ids.extend(replacement_node_ids.clone());
                node_ids
            }
            Self::ValidationRuleMigration {
                from_node_id,
                to_node_id,
                ..
            } => vec![from_node_id.clone(), to_node_id.clone()],
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "default reference planning allocates an owned Vec through non-const stable APIs"
        )
    )]
    fn default_reference_kinds(&self) -> Vec<RefactorReferenceKind> {
        match self {
            Self::RenameColumn { .. } => vec![
                RefactorReferenceKind::TransformationColumn,
                RefactorReferenceKind::ValidationExpression,
                RefactorReferenceKind::JoinKey,
                RefactorReferenceKind::SqlExpression,
            ],
            Self::ReplaceTransformation { .. } => vec![
                RefactorReferenceKind::TransformationConfig,
                RefactorReferenceKind::OutputPort,
                RefactorReferenceKind::ValidationExpression,
            ],
            Self::SplitNode { .. } => vec![
                RefactorReferenceKind::InputSource,
                RefactorReferenceKind::OutputPort,
                RefactorReferenceKind::ValidationExpression,
            ],
            Self::ValidationRuleMigration { .. } => vec![
                RefactorReferenceKind::ValidationExpression,
                RefactorReferenceKind::ValidationRule,
            ],
        }
    }

    fn validate(&self) -> Result<(), RefactorSessionRecordError> {
        match self {
            Self::RenameColumn {
                node_id,
                from_column,
                to_column,
            } => {
                require_non_empty("node_id", node_id)?;
                require_non_empty("from_column", from_column)?;
                require_non_empty("to_column", to_column)?;
                if from_column == to_column {
                    return Err(RefactorSessionRecordError::NoOpRefactor {
                        field: "column".to_string(),
                    });
                }
            }
            Self::ReplaceTransformation {
                node_id,
                from_type,
                to_type,
                ..
            } => {
                require_non_empty("node_id", node_id)?;
                require_non_empty("from_type", from_type)?;
                require_non_empty("to_type", to_type)?;
                if from_type == to_type {
                    return Err(RefactorSessionRecordError::NoOpRefactor {
                        field: "transformation_type".to_string(),
                    });
                }
            }
            Self::SplitNode {
                source_node_id,
                replacement_node_ids,
            } => {
                require_non_empty("source_node_id", source_node_id)?;
                if replacement_node_ids.is_empty() {
                    return Err(RefactorSessionRecordError::MissingReplacementNode);
                }
                for node_id in replacement_node_ids {
                    require_non_empty("replacement_node_id", node_id)?;
                }
            }
            Self::ValidationRuleMigration {
                from_node_id,
                to_node_id,
                ..
            } => {
                require_non_empty("from_node_id", from_node_id)?;
                require_non_empty("to_node_id", to_node_id)?;
            }
        }
        Ok(())
    }
}

/// Scope considered by a refactor session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefactorScope {
    /// Nodes touched by the requested refactor or reference migration.
    pub affected_node_ids: Vec<String>,
    /// Reference families that were inspected for migration.
    pub affected_reference_kinds: Vec<RefactorReferenceKind>,
}

/// Kinds of durable graph references a refactor can inspect or migrate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefactorReferenceKind {
    /// Node input-source reference.
    InputSource,
    /// Node output port or named output reference.
    OutputPort,
    /// Transformation's input/output column reference.
    TransformationColumn,
    /// Transformation config or parameter reference.
    TransformationConfig,
    /// Join-key reference.
    JoinKey,
    /// Validation expression or column reference.
    ValidationExpression,
    /// Validation-rule identity reference.
    ValidationRule,
    /// SQL expression reference.
    SqlExpression,
}

/// One structured graph edit recorded by a refactor session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RefactorOperation {
    /// A column reference was renamed through metadata-aware rewriting.
    RenameColumnReference {
        /// Reference that was edited.
        reference: RefactorReference,
        /// Original column name.
        from_column: String,
        /// Replacement column name.
        to_column: String,
    },
    /// A transformation was replaced.
    ReplaceTransformation {
        /// Node containing the transformation.
        node_id: String,
        /// Durable transformation index.
        transformation_index: u32,
        /// Transformation type before replacement.
        from_type: String,
        /// Transformation type after replacement.
        to_type: String,
    },
    /// A downstream reference was redirected after a split.
    RedirectNodeReference {
        /// Reference that was redirected.
        reference: RefactorReference,
        /// Original target node.
        from_node_id: String,
        /// Replacement target node.
        to_node_id: String,
    },
    /// A validation rule moved or was rewritten.
    MigrateValidationRule {
        /// Node that owned the validation before migration.
        from_node_id: String,
        /// Node that owns the validation after migration.
        to_node_id: String,
        /// Validation-rule index before migration.
        rule_index: u32,
    },
}

impl RefactorOperation {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "BTreeSet mutation is not const on the pinned compiler"
        )
    )]
    fn collect_node_ids<'a>(&'a self, node_ids: &mut BTreeSet<&'a str>) {
        match self {
            Self::RenameColumnReference { reference, .. } => {
                node_ids.insert(reference.node_id.as_str());
            }
            Self::ReplaceTransformation { node_id, .. } => {
                node_ids.insert(node_id.as_str());
            }
            Self::RedirectNodeReference {
                reference,
                from_node_id,
                to_node_id,
            } => {
                node_ids.insert(reference.node_id.as_str());
                node_ids.insert(from_node_id.as_str());
                node_ids.insert(to_node_id.as_str());
            }
            Self::MigrateValidationRule {
                from_node_id,
                to_node_id,
                ..
            } => {
                node_ids.insert(from_node_id.as_str());
                node_ids.insert(to_node_id.as_str());
            }
        }
    }
}

/// A durable reference inside a pipeline graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefactorReference {
    /// Node that owns the reference.
    pub node_id: String,
    /// Reference family.
    pub kind: RefactorReferenceKind,
    /// Stable path to the field or expression inside the owning node.
    pub path: String,
}

impl RefactorReference {
    /// Create a durable reference path.
    pub fn new(
        node_id: impl Into<String>,
        kind: RefactorReferenceKind,
        path: impl Into<String>,
    ) -> Self {
        Self {
            node_id: node_id.into(),
            kind,
            path: path.into(),
        }
    }

    fn validate(&self) -> Result<(), RefactorSessionRecordError> {
        require_non_empty("reference.node_id", &self.node_id)?;
        require_non_empty("reference.path", &self.path)
    }
}

/// A successfully migrated durable reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefactorReferenceMigration {
    /// Reference that was migrated.
    pub reference: RefactorReference,
    /// Human-readable before value, expression, or target.
    pub before: String,
    /// Human-readable after value, expression, or target.
    pub after: String,
}

impl RefactorReferenceMigration {
    /// Create a migration record.
    pub fn new(
        reference: RefactorReference,
        before: impl Into<String>,
        after: impl Into<String>,
    ) -> Self {
        Self {
            reference,
            before: before.into(),
            after: after.into(),
        }
    }

    fn validate(&self) -> Result<(), RefactorSessionRecordError> {
        self.reference.validate()?;
        require_non_empty("migration.before", &self.before)?;
        require_non_empty("migration.after", &self.after)
    }
}

/// An unresolved reference left explicit after a partial refactor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnresolvedRefactorReference {
    /// Reference that could not be updated automatically.
    pub reference: RefactorReference,
    /// Why automatic migration was unsafe or impossible.
    pub reason: UnresolvedRefactorReason,
    /// Operator/UI guidance for resolving the reference.
    pub guidance: String,
}

impl UnresolvedRefactorReference {
    /// Create an unresolved-reference record.
    pub fn new(
        reference: RefactorReference,
        reason: UnresolvedRefactorReason,
        guidance: impl Into<String>,
    ) -> Self {
        Self {
            reference,
            reason,
            guidance: guidance.into(),
        }
    }

    fn validate(&self) -> Result<(), RefactorSessionRecordError> {
        self.reference.validate()?;
        require_non_empty("unresolved.guidance", &self.guidance)
    }
}

/// Reason a reference stayed unresolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnresolvedRefactorReason {
    /// Multiple targets or parse trees could match.
    AmbiguousReference,
    /// Reference syntax was not understood by the structured migrator.
    UnsupportedReferenceSyntax,
    /// Referenced node, column, output, or rule was missing.
    MissingTarget,
    /// Automatic rewrite would change behavior.
    BehaviorChangeRisk,
}

impl UnresolvedRefactorReason {
    /// Stable diagnostic reason code.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "refactor reason codes are exhaustive so new reasons require an explicit stable code"
        )
    )]
    pub const fn code(self) -> &'static str {
        match self {
            Self::AmbiguousReference => "ambiguous_reference",
            Self::UnsupportedReferenceSyntax => "unsupported_reference_syntax",
            Self::MissingTarget => "missing_target",
            Self::BehaviorChangeRisk => "behavior_change_risk",
        }
    }
}

/// Compatibility note for UI/operator surfaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompatibilityNote {
    /// Optional node affected by this note.
    pub node_id: Option<String>,
    /// Whether unaffected execution paths may continue.
    pub unaffected_subgraph_runnable: bool,
    /// Human-readable compatibility note.
    pub message: String,
}

impl CompatibilityNote {
    /// Create a compatibility note.
    pub fn new(
        node_id: Option<String>,
        unaffected_subgraph_runnable: bool,
        message: impl Into<String>,
    ) -> Self {
        Self {
            node_id,
            unaffected_subgraph_runnable,
            message: message.into(),
        }
    }
}

/// Severity for validation/UI-facing refactor diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefactorDiagnosticSeverity {
    /// Error that should block the affected node path before execution.
    Error,
    /// Warning that should be visible but does not block the node by itself.
    Warning,
    /// Informational note that does not restrict execution.
    Info,
}

/// Execution disposition for a node after a refactor session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefactorExecutionDisposition {
    /// The node owns an unresolved reference and should not run until it is fixed.
    BlockedByUnresolvedReference,
    /// The node was affected by the refactor but has no unresolved reference blocking it.
    RunnableWithRefactorDiagnostics,
    /// The node is outside the affected refactor scope and can remain runnable.
    RunnableUnaffected,
}

/// Display-ready diagnostic derived from a refactor session record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefactorDiagnostic {
    /// Stable machine-readable diagnostic code.
    pub code: String,
    /// Diagnostic severity for validation and UI surfaces.
    pub severity: RefactorDiagnosticSeverity,
    /// Optional node the diagnostic applies to.
    pub node_id: Option<String>,
    /// Optional durable reference path inside the node.
    pub reference_path: Option<String>,
    /// Human-readable diagnostic summary.
    pub message: String,
    /// Operator/UI guidance for resolving or interpreting the diagnostic.
    pub guidance: String,
    /// Execution disposition implied for the referenced node.
    pub execution_disposition: RefactorExecutionDisposition,
}

impl RefactorDiagnostic {
    fn from_unresolved(unresolved: &UnresolvedRefactorReference) -> Self {
        let reference = &unresolved.reference;
        Self {
            code: "refactor.unresolved_reference".to_string(),
            severity: RefactorDiagnosticSeverity::Error,
            node_id: Some(reference.node_id.clone()),
            reference_path: Some(reference.path.clone()),
            message: format!(
                "unresolved {} refactor reference at {}",
                unresolved.reason.code(),
                reference.path
            ),
            guidance: unresolved.guidance.clone(),
            execution_disposition: RefactorExecutionDisposition::BlockedByUnresolvedReference,
        }
    }

    fn from_compatibility_note(note: &CompatibilityNote) -> Self {
        let (code, severity, execution_disposition) = if note.unaffected_subgraph_runnable {
            (
                "refactor.unaffected_subgraph_runnable",
                RefactorDiagnosticSeverity::Info,
                RefactorExecutionDisposition::RunnableUnaffected,
            )
        } else {
            (
                "refactor.execution_requires_review",
                RefactorDiagnosticSeverity::Warning,
                RefactorExecutionDisposition::RunnableWithRefactorDiagnostics,
            )
        };
        Self {
            code: code.to_string(),
            severity,
            node_id: note.node_id.clone(),
            reference_path: None,
            message: note.message.clone(),
            guidance: note.message.clone(),
            execution_disposition,
        }
    }

    fn sort_key(&self) -> (RefactorDiagnosticSeverity, &str, &str, &str) {
        (
            self.severity,
            self.node_id.as_deref().unwrap_or(""),
            self.reference_path.as_deref().unwrap_or(""),
            self.code.as_str(),
        )
    }
}

/// Validation errors for malformed refactor-session records.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RefactorSessionRecordError {
    /// The caller did not provide a session ID.
    #[error("refactor session is missing session_id")]
    MissingSessionId,
    /// The durable record schema version is not supported.
    #[error("unsupported refactor session schema version {actual}")]
    UnsupportedSchemaVersion {
        /// Actual schema version from the record.
        actual: u32,
    },
    /// A required field was blank.
    #[error("refactor session field {field} must not be empty")]
    EmptyField {
        /// Name of the empty field.
        field: String,
    },
    /// The refactor would not change the referenced value.
    #[error("refactor session is a no-op for {field}")]
    NoOpRefactor {
        /// Field that did not change.
        field: String,
    },
    /// Split-node records need at least one replacement node.
    #[error("split-node refactor session is missing replacement nodes")]
    MissingReplacementNode,
    /// The session did not describe any affected nodes.
    #[error("refactor session scope must include at least one affected node")]
    EmptyScope,
}

fn require_non_empty(field: &str, value: &str) -> Result<(), RefactorSessionRecordError> {
    if value.trim().is_empty() {
        Err(RefactorSessionRecordError::EmptyField {
            field: field.to_string(),
        })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SESSION_ID: &str = "refactor-session-001";

    #[test]
    fn rename_column_record_tracks_migrated_and_unresolved_references() {
        let mut record =
            RefactorSessionRecord::rename_column(SESSION_ID, "input-node", "customer_name", "name");
        record
            .operations
            .push(RefactorOperation::RenameColumnReference {
                reference: RefactorReference::new(
                    "normalize-node",
                    RefactorReferenceKind::TransformationColumn,
                    "transformations[0].column",
                ),
                from_column: "customer_name".to_string(),
                to_column: "name".to_string(),
            });
        record
            .migrated_references
            .push(RefactorReferenceMigration::new(
                RefactorReference::new(
                    "validation-node",
                    RefactorReferenceKind::ValidationExpression,
                    "validations[0].expression",
                ),
                "customer_name != ''",
                "name != ''",
            ));
        record
            .unresolved_references
            .push(UnresolvedRefactorReference::new(
                RefactorReference::new(
                    "sql-node",
                    RefactorReferenceKind::SqlExpression,
                    "transformations[1].where_clause",
                ),
                UnresolvedRefactorReason::AmbiguousReference,
                "Review quoted SQL identifier before running sql-node.",
            ));

        assert_eq!(record.validate(), Ok(()));
        assert!(!record.is_complete());
        assert_eq!(
            record.affected_node_ids(),
            vec![
                "input-node",
                "normalize-node",
                "sql-node",
                "validation-node"
            ]
        );
    }

    #[test]
    fn session_constructors_cover_declared_refactor_kinds() {
        let replace = RefactorSessionRecord::replace_transformation(
            SESSION_ID,
            "normalize-node",
            2,
            "Trim",
            "NormalizeWhitespace",
        );
        let split = RefactorSessionRecord::split_node(
            SESSION_ID,
            "combined-node",
            vec!["clean-node".to_string(), "validate-node".to_string()],
        );
        let validation =
            RefactorSessionRecord::validation_rule_migration(SESSION_ID, "old-node", "new-node", 7);

        assert_eq!(replace.validate(), Ok(()));
        assert_eq!(split.validate(), Ok(()));
        assert_eq!(validation.validate(), Ok(()));
        assert!(matches!(
            replace.kind,
            RefactorSessionKind::ReplaceTransformation { .. }
        ));
        assert!(matches!(split.kind, RefactorSessionKind::SplitNode { .. }));
        assert!(matches!(
            validation.kind,
            RefactorSessionKind::ValidationRuleMigration { .. }
        ));
    }

    #[test]
    fn complete_session_has_no_unresolved_references() {
        let mut record = RefactorSessionRecord::split_node(
            SESSION_ID,
            "combined-node",
            vec!["clean-node".to_string(), "export-node".to_string()],
        );
        record
            .operations
            .push(RefactorOperation::RedirectNodeReference {
                reference: RefactorReference::new(
                    "export-node",
                    RefactorReferenceKind::InputSource,
                    "input_source.node_id",
                ),
                from_node_id: "combined-node".to_string(),
                to_node_id: "clean-node".to_string(),
            });
        record.compatibility_notes.push(CompatibilityNote::new(
            Some("export-node".to_string()),
            true,
            "Downstream export stays runnable after input redirection.",
        ));

        assert_eq!(record.validate(), Ok(()));
        assert!(record.is_complete());
        assert_eq!(
            record.affected_node_ids(),
            vec!["clean-node", "combined-node", "export-node"]
        );
    }

    #[test]
    fn validation_rejects_noop_or_under_specified_records() {
        let noop = RefactorSessionRecord::rename_column(SESSION_ID, "node", "same", "same");
        let missing_replacement = RefactorSessionRecord::split_node(SESSION_ID, "node", Vec::new());
        let missing_reference = UnresolvedRefactorReference::new(
            RefactorReference::new("node", RefactorReferenceKind::JoinKey, ""),
            UnresolvedRefactorReason::UnsupportedReferenceSyntax,
            "Review join key manually.",
        );
        let mut record = RefactorSessionRecord::replace_transformation(
            SESSION_ID,
            "node",
            0,
            "Trim",
            "NormalizeWhitespace",
        );
        record.unresolved_references.push(missing_reference);

        assert!(matches!(
            noop.validate(),
            Err(RefactorSessionRecordError::NoOpRefactor { .. })
        ));
        assert_eq!(
            missing_replacement.validate(),
            Err(RefactorSessionRecordError::MissingReplacementNode)
        );
        assert!(matches!(
            record.validate(),
            Err(RefactorSessionRecordError::EmptyField { .. })
        ));
    }

    #[test]
    fn diagnostics_block_unresolved_references_but_keep_unaffected_nodes_runnable() {
        let mut record =
            RefactorSessionRecord::rename_column(SESSION_ID, "input-node", "customer_name", "name");
        record
            .unresolved_references
            .push(UnresolvedRefactorReference::new(
                RefactorReference::new(
                    "sql-node",
                    RefactorReferenceKind::SqlExpression,
                    "transformations[1].where_clause",
                ),
                UnresolvedRefactorReason::AmbiguousReference,
                "Review quoted SQL identifier before running sql-node.",
            ));
        record.compatibility_notes.push(CompatibilityNote::new(
            Some("export-node".to_string()),
            true,
            "export-node is outside the affected refactor path and remains runnable.",
        ));
        let candidate_node_ids = vec![
            "export-node".to_string(),
            "input-node".to_string(),
            "sql-node".to_string(),
            "audit-node".to_string(),
        ];

        let diagnostics = record.diagnostics();

        assert_eq!(record.blocked_node_ids(), vec!["sql-node"]);
        assert_eq!(diagnostics.len(), 2);
        assert_eq!(diagnostics[0].code, "refactor.unresolved_reference");
        assert_eq!(diagnostics[0].severity, RefactorDiagnosticSeverity::Error);
        assert_eq!(
            diagnostics[0].execution_disposition,
            RefactorExecutionDisposition::BlockedByUnresolvedReference
        );
        assert_eq!(diagnostics[0].node_id.as_deref(), Some("sql-node"));
        assert_eq!(
            diagnostics[0].message,
            "unresolved ambiguous_reference refactor reference at transformations[1].where_clause"
        );
        assert_eq!(
            record.node_execution_disposition("sql-node"),
            RefactorExecutionDisposition::BlockedByUnresolvedReference
        );
        assert_eq!(
            record.node_execution_disposition("input-node"),
            RefactorExecutionDisposition::RunnableWithRefactorDiagnostics
        );
        assert_eq!(
            record.node_execution_disposition("audit-node"),
            RefactorExecutionDisposition::RunnableUnaffected
        );
        assert_eq!(
            record.runnable_unaffected_node_ids(&candidate_node_ids),
            vec!["audit-node".to_string(), "export-node".to_string()]
        );
    }

    #[test]
    fn serde_uses_stable_snake_case_kind_tags() {
        let record = RefactorSessionRecord::validation_rule_migration(
            SESSION_ID,
            "raw-node",
            "clean-node",
            3,
        );
        let json = serde_json::to_string(&record).expect("record serializes");

        assert!(json.contains(r#""schema_version":1"#));
        assert!(json.contains(r#""type":"validation_rule_migration""#));
        assert!(json
            .contains(r#""affected_reference_kinds":["validation_expression","validation_rule"]"#));
    }
}
