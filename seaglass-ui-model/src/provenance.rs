//! Redacted node provenance presentation.
//!
//! This module is a pure presenter: execution shells provide raw facts and the
//! presenter returns safe, structured rows for node cards and detail panels.

use serde::{Deserialize, Serialize};
use thiserror::Error;

const MAX_DISPLAY_VALUE_CHARS: usize = 96;
const REDACTED_VALUE: &str = "[redacted]";
const UNKNOWN_VALUE: &str = "unknown";
const CREDENTIAL_MARKERS: [&str; 6] = [
    "password=",
    "token=",
    "secret=",
    "apikey=",
    "api_key=",
    "bearer ",
];

/// Raw node provenance facts from execution, cache, validation, and storage shells.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeProvenanceFacts {
    pub node_id: String,
    pub execution: Option<NodeExecutionProvenance>,
    pub cache: Option<NodeCacheProvenance>,
    pub artifact: Option<NodeArtifactProvenance>,
    pub validation: Option<NodeValidationProvenance>,
    pub schema: Option<NodeSchemaProvenance>,
    pub receipt: Option<NodeReceiptProvenance>,
    pub shape: Option<NodeShapeProvenance>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeExecutionProvenance {
    pub recomputed: bool,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeCacheStatus {
    Hit,
    Miss,
    Stale,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeCacheProvenance {
    pub status: NodeCacheStatus,
    pub cache_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeArtifactProvenance {
    pub artifact_label: String,
    pub artifact_uri: Option<String>,
    pub redacted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeValidationProvenance {
    pub report_id: Option<String>,
    pub passed: bool,
    pub issue_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeSchemaProvenance {
    pub column_count: u32,
    pub schema_hash: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeReceiptProvenance {
    pub receipt_id: Option<String>,
    pub receipt_link: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeShapeProvenance {
    pub row_count: Option<u64>,
    pub column_count: Option<u32>,
}

/// Redacted panel view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeProvenancePresentation {
    pub node_id: String,
    pub badges: Vec<NodeProvenanceBadge>,
    pub rows: Vec<NodeProvenanceRow>,
    pub freshness: NodeProvenanceFreshness,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeProvenanceBadge {
    pub label: String,
    pub tone: NodeProvenanceTone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeProvenanceRow {
    pub label: String,
    pub value: String,
    pub link: Option<String>,
    pub tone: NodeProvenanceTone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeProvenanceTone {
    Good,
    Neutral,
    Warning,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeProvenanceFreshness {
    Fresh,
    Incomplete,
    Stale,
}

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum NodeProvenanceError {
    #[error("node provenance requires a node id")]
    EmptyNodeId,
}

fn has_credential_marker(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    CREDENTIAL_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
}

fn looks_like_full_path(value: &str) -> bool {
    value.starts_with('/') || value.contains(":\\")
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "freshness mutation uses derived enum equality outside stable const trait support"
    )
)]
fn mark_incomplete(presentation: &mut NodeProvenancePresentation) {
    if presentation.freshness == NodeProvenanceFreshness::Fresh {
        presentation.freshness = NodeProvenanceFreshness::Incomplete;
    }
}

fn truncate_value(value: &str) -> String {
    if value.chars().count() <= MAX_DISPLAY_VALUE_CHARS {
        return value.to_string();
    }

    let mut truncated: String = value.chars().take(MAX_DISPLAY_VALUE_CHARS).collect();
    truncated.push('…');
    truncated
}

fn redacted_value(value: &str) -> String {
    if has_credential_marker(value) || looks_like_full_path(value) {
        REDACTED_VALUE.to_string()
    } else {
        truncate_value(value)
    }
}

fn optional_value(value: &Option<String>) -> String {
    value
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(redacted_value)
        .unwrap_or_else(|| UNKNOWN_VALUE.to_string())
}

fn badge(label: impl Into<String>, tone: NodeProvenanceTone) -> NodeProvenanceBadge {
    NodeProvenanceBadge {
        label: label.into(),
        tone,
    }
}

fn row(
    label: impl Into<String>,
    value: impl Into<String>,
    tone: NodeProvenanceTone,
) -> NodeProvenanceRow {
    NodeProvenanceRow {
        label: label.into(),
        value: value.into(),
        link: None,
        tone,
    }
}

fn linked_row(
    label: impl Into<String>,
    value: impl Into<String>,
    link: Option<String>,
    tone: NodeProvenanceTone,
) -> NodeProvenanceRow {
    NodeProvenanceRow {
        label: label.into(),
        value: value.into(),
        link,
        tone,
    }
}

fn execution_rows(
    presentation: &mut NodeProvenancePresentation,
    execution: &Option<NodeExecutionProvenance>,
) {
    match execution {
        Some(execution) if execution.recomputed => {
            presentation
                .badges
                .push(badge("recomputed output", NodeProvenanceTone::Good));
            presentation.rows.push(row(
                "Execution",
                format!("recomputed at {}", optional_value(&execution.finished_at)),
                NodeProvenanceTone::Good,
            ));
        }
        Some(execution) => {
            presentation
                .badges
                .push(badge("reused output", NodeProvenanceTone::Neutral));
            presentation.rows.push(row(
                "Execution",
                format!(
                    "reused output at {}",
                    optional_value(&execution.finished_at)
                ),
                NodeProvenanceTone::Neutral,
            ));
        }
        None => {
            presentation
                .rows
                .push(row("Execution", UNKNOWN_VALUE, NodeProvenanceTone::Warning));
            mark_incomplete(presentation);
        }
    }
}

fn cache_rows(presentation: &mut NodeProvenancePresentation, cache: &Option<NodeCacheProvenance>) {
    match cache {
        Some(NodeCacheProvenance {
            status: NodeCacheStatus::Hit,
            cache_key,
        }) => {
            presentation
                .badges
                .push(badge("cache hit", NodeProvenanceTone::Good));
            presentation.rows.push(row(
                "Cache",
                format!("hit {}", optional_value(cache_key)),
                NodeProvenanceTone::Good,
            ));
        }
        Some(NodeCacheProvenance {
            status: NodeCacheStatus::Miss,
            cache_key,
        }) => {
            presentation
                .badges
                .push(badge("cache miss", NodeProvenanceTone::Neutral));
            presentation.rows.push(row(
                "Cache",
                format!("miss {}", optional_value(cache_key)),
                NodeProvenanceTone::Neutral,
            ));
        }
        Some(NodeCacheProvenance {
            status: NodeCacheStatus::Stale,
            cache_key,
        }) => {
            presentation
                .badges
                .push(badge("stale cache", NodeProvenanceTone::Warning));
            presentation.rows.push(row(
                "Cache",
                format!("stale {}", optional_value(cache_key)),
                NodeProvenanceTone::Warning,
            ));
            presentation.freshness = NodeProvenanceFreshness::Stale;
        }
        None => {
            presentation
                .rows
                .push(row("Cache", UNKNOWN_VALUE, NodeProvenanceTone::Warning));
            mark_incomplete(presentation);
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "artifact presentation appends redacted owned rows through non-const collection APIs"
    )
)]
fn artifact_rows(
    presentation: &mut NodeProvenancePresentation,
    artifact: &Option<NodeArtifactProvenance>,
) {
    match artifact {
        Some(artifact) if artifact.redacted => {
            presentation.rows.push(row(
                "Source artifact",
                REDACTED_VALUE,
                NodeProvenanceTone::Neutral,
            ));
        }
        Some(artifact) => {
            presentation.rows.push(row(
                "Source artifact",
                redacted_value(&artifact.artifact_label),
                NodeProvenanceTone::Neutral,
            ));
            presentation.rows.push(row(
                "Artifact URI",
                optional_value(&artifact.artifact_uri),
                NodeProvenanceTone::Neutral,
            ));
        }
        None => {
            presentation.rows.push(row(
                "Source artifact",
                UNKNOWN_VALUE,
                NodeProvenanceTone::Warning,
            ));
            mark_incomplete(presentation);
        }
    }
}

fn validation_rows(
    presentation: &mut NodeProvenancePresentation,
    validation: &Option<NodeValidationProvenance>,
) {
    match validation {
        Some(validation) => {
            let tone = if validation.passed {
                NodeProvenanceTone::Good
            } else {
                NodeProvenanceTone::Danger
            };
            presentation.badges.push(badge(
                format!("{} validation issues", validation.issue_count),
                tone,
            ));
            presentation.rows.push(row(
                "Validation report",
                optional_value(&validation.report_id),
                tone,
            ));
        }
        None => {
            presentation.rows.push(row(
                "Validation report",
                UNKNOWN_VALUE,
                NodeProvenanceTone::Warning,
            ));
            mark_incomplete(presentation);
        }
    }
}

fn schema_rows(
    presentation: &mut NodeProvenancePresentation,
    schema: &Option<NodeSchemaProvenance>,
) {
    match schema {
        Some(schema) => {
            presentation.rows.push(row(
                "Schema",
                format!("{} columns", schema.column_count),
                NodeProvenanceTone::Neutral,
            ));
            presentation.rows.push(row(
                "Schema hash",
                optional_value(&schema.schema_hash),
                NodeProvenanceTone::Neutral,
            ));
        }
        None => {
            presentation
                .rows
                .push(row("Schema", UNKNOWN_VALUE, NodeProvenanceTone::Warning));
            mark_incomplete(presentation);
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "receipt presentation filters, clones, and appends owned link data through non-const APIs"
    )
)]
fn receipt_rows(
    presentation: &mut NodeProvenancePresentation,
    receipt: &Option<NodeReceiptProvenance>,
) {
    match receipt {
        Some(receipt) => {
            let receipt_value = optional_value(&receipt.receipt_id);
            let link = receipt
                .receipt_link
                .as_ref()
                .filter(|link| !has_credential_marker(link) && !looks_like_full_path(link))
                .cloned();
            presentation.rows.push(linked_row(
                "Receipt",
                receipt_value,
                link,
                NodeProvenanceTone::Neutral,
            ));
        }
        None => {
            presentation
                .rows
                .push(row("Receipt", UNKNOWN_VALUE, NodeProvenanceTone::Warning));
            mark_incomplete(presentation);
        }
    }
}

fn shape_rows(presentation: &mut NodeProvenancePresentation, shape: &Option<NodeShapeProvenance>) {
    if let Some(shape) = shape {
        let rows = shape
            .row_count
            .map(|row_count| row_count.to_string())
            .unwrap_or_else(|| UNKNOWN_VALUE.to_string());
        let columns = shape
            .column_count
            .map(|column_count| column_count.to_string())
            .unwrap_or_else(|| UNKNOWN_VALUE.to_string());
        presentation.rows.push(row(
            "Shape",
            format!("{} rows × {} columns", rows, columns),
            NodeProvenanceTone::Neutral,
        ));
    } else {
        presentation
            .rows
            .push(row("Shape", UNKNOWN_VALUE, NodeProvenanceTone::Warning));
        mark_incomplete(presentation);
    }
}

/// Derive safe structured node provenance rows.
pub fn present_node_provenance(
    facts: NodeProvenanceFacts,
) -> Result<NodeProvenancePresentation, NodeProvenanceError> {
    if facts.node_id.trim().is_empty() {
        return Err(NodeProvenanceError::EmptyNodeId);
    }

    let mut presentation = NodeProvenancePresentation {
        node_id: facts.node_id,
        badges: Vec::new(),
        rows: Vec::new(),
        freshness: NodeProvenanceFreshness::Fresh,
    };

    execution_rows(&mut presentation, &facts.execution);
    cache_rows(&mut presentation, &facts.cache);
    artifact_rows(&mut presentation, &facts.artifact);
    validation_rows(&mut presentation, &facts.validation);
    schema_rows(&mut presentation, &facts.schema);
    shape_rows(&mut presentation, &facts.shape);
    receipt_rows(&mut presentation, &facts.receipt);

    Ok(presentation)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODE_ID: &str = "node-a";
    const FINISHED_AT: &str = "2026-07-03T12:00:00Z";
    const CACHE_KEY: &str = "cache-key-1";
    const ARTIFACT_LABEL: &str = "sample input";
    const ARTIFACT_URI: &str = "artifact://input-a";
    const REPORT_ID: &str = "validation-report-a";
    const SCHEMA_HASH: &str = "schema-hash-a";
    const RECEIPT_ID: &str = "receipt-a";
    const RECEIPT_LINK: &str = "seaglass://receipts/receipt-a";
    const ROW_COUNT: u64 = 42;
    const COLUMN_COUNT: u32 = 7;

    fn complete_facts(cache_status: NodeCacheStatus, recomputed: bool) -> NodeProvenanceFacts {
        NodeProvenanceFacts {
            node_id: NODE_ID.to_string(),
            execution: Some(NodeExecutionProvenance {
                recomputed,
                finished_at: Some(FINISHED_AT.to_string()),
            }),
            cache: Some(NodeCacheProvenance {
                status: cache_status,
                cache_key: Some(CACHE_KEY.to_string()),
            }),
            artifact: Some(NodeArtifactProvenance {
                artifact_label: ARTIFACT_LABEL.to_string(),
                artifact_uri: Some(ARTIFACT_URI.to_string()),
                redacted: false,
            }),
            validation: Some(NodeValidationProvenance {
                report_id: Some(REPORT_ID.to_string()),
                passed: true,
                issue_count: 0,
            }),
            schema: Some(NodeSchemaProvenance {
                column_count: COLUMN_COUNT,
                schema_hash: Some(SCHEMA_HASH.to_string()),
            }),
            receipt: Some(NodeReceiptProvenance {
                receipt_id: Some(RECEIPT_ID.to_string()),
                receipt_link: Some(RECEIPT_LINK.to_string()),
            }),
            shape: Some(NodeShapeProvenance {
                row_count: Some(ROW_COUNT),
                column_count: Some(COLUMN_COUNT),
            }),
        }
    }

    fn values(presentation: &NodeProvenancePresentation) -> Vec<String> {
        presentation
            .rows
            .iter()
            .map(|row| row.value.clone())
            .collect()
    }

    #[test]
    fn presents_recomputed_cache_hit_shape_schema_validation_artifact_and_receipt() {
        let presentation = present_node_provenance(complete_facts(NodeCacheStatus::Hit, true))
            .expect("present provenance");

        assert_eq!(presentation.freshness, NodeProvenanceFreshness::Fresh);
        assert!(presentation
            .badges
            .iter()
            .any(|badge| badge.label == "recomputed output"));
        assert!(presentation
            .badges
            .iter()
            .any(|badge| badge.label == "cache hit"));
        assert!(values(&presentation)
            .iter()
            .any(|value| value.contains("42 rows")));
        assert!(values(&presentation)
            .iter()
            .any(|value| value.contains(SCHEMA_HASH)));
        assert!(values(&presentation)
            .iter()
            .any(|value| value.contains(REPORT_ID)));
        assert!(values(&presentation)
            .iter()
            .any(|value| value.contains(ARTIFACT_LABEL)));
        assert!(presentation
            .rows
            .iter()
            .any(|row| row.link.as_deref() == Some(RECEIPT_LINK)));
    }

    #[test]
    fn presents_cache_miss_and_validation_failure_without_claiming_cache_hit() {
        let mut facts = complete_facts(NodeCacheStatus::Miss, false);
        facts.validation = Some(NodeValidationProvenance {
            report_id: Some(REPORT_ID.to_string()),
            passed: false,
            issue_count: 3,
        });

        let presentation = present_node_provenance(facts).expect("present provenance");

        assert!(presentation
            .badges
            .iter()
            .any(|badge| badge.label == "cache miss"));
        assert!(presentation
            .badges
            .iter()
            .any(|badge| badge.label == "3 validation issues"
                && badge.tone == NodeProvenanceTone::Danger));
        assert!(!presentation
            .badges
            .iter()
            .any(|badge| badge.label == "cache hit"));
    }

    #[test]
    fn marks_missing_and_stale_provenance_as_not_fresh() {
        let mut stale = complete_facts(NodeCacheStatus::Stale, true);
        stale.receipt = None;
        stale.validation = None;

        let presentation = present_node_provenance(stale).expect("present provenance");

        assert_eq!(presentation.freshness, NodeProvenanceFreshness::Stale);
        assert!(values(&presentation)
            .iter()
            .any(|value| value == UNKNOWN_VALUE));
        assert!(presentation
            .badges
            .iter()
            .any(|badge| badge.label == "stale cache"));
    }

    #[test]
    fn redacts_full_paths_credentials_explicit_artifacts_and_oversized_values() {
        let mut facts = complete_facts(NodeCacheStatus::Hit, true);
        facts.artifact = Some(NodeArtifactProvenance {
            artifact_label: "/home/user/secret/input.csv".to_string(),
            artifact_uri: Some("s3://bucket/path/token=secret".to_string()),
            redacted: false,
        });
        facts.receipt = Some(NodeReceiptProvenance {
            receipt_id: Some("bearer secret".to_string()),
            receipt_link: Some("/tmp/private/receipt.json".to_string()),
        });
        facts.schema = Some(NodeSchemaProvenance {
            column_count: COLUMN_COUNT,
            schema_hash: Some("x".repeat(MAX_DISPLAY_VALUE_CHARS.saturating_add(1))),
        });

        let presentation = present_node_provenance(facts).expect("present provenance");
        let values = values(&presentation);

        assert!(values.iter().any(|value| value == REDACTED_VALUE));
        assert!(values.iter().any(|value| value.ends_with('…')));
        assert!(!presentation
            .rows
            .iter()
            .any(|row| row.link.as_deref() == Some("/tmp/private/receipt.json")));
    }

    #[test]
    fn rejects_empty_node_id() {
        let facts = NodeProvenanceFacts {
            node_id: String::new(),
            ..NodeProvenanceFacts::default()
        };

        assert_eq!(
            present_node_provenance(facts),
            Err(NodeProvenanceError::EmptyNodeId)
        );
    }
}
