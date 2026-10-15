//! Pure node-card diagnostic badge presentation.

use serde::{Deserialize, Serialize};

const MAX_DIAGNOSTIC_MESSAGE_CHARS: usize = 88;
const SUCCESS_ORDER: u16 = 10;
const RUNNING_ORDER: u16 = 20;
const BLOCKED_ORDER: u16 = 30;
const MISSING_INPUT_ORDER: u16 = 40;
const SCHEMA_ORDER: u16 = 50;
const VALIDATION_ORDER: u16 = 60;
const CACHE_ORDER: u16 = 70;
const DIRTY_ORDER: u16 = 80;
const EXTERNAL_ORDER: u16 = 90;
const UNKNOWN_ORDER: u16 = 100;

/// Raw node card diagnostic facts supplied by UI shells.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDiagnosticFacts {
    pub node_id: String,
    pub execution: NodeExecutionDiagnostic,
    pub cache: Option<NodeCacheDiagnostic>,
    pub dirty: bool,
    pub validation: Option<NodeValidationDiagnostic>,
    pub schema: Option<NodeSchemaDiagnostic>,
    pub missing_input: bool,
    pub blocked: Option<NodeBlockedDiagnostic>,
    pub external: Vec<ExternalNodeDiagnosticFact>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeExecutionDiagnostic {
    #[default]
    Unknown,
    Successful,
    Running,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeCacheDiagnostic {
    Hit,
    Miss,
    Stale,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeValidationDiagnostic {
    pub report_available: bool,
    pub issue_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeSchemaDiagnostic {
    pub expected_columns: u32,
    pub actual_columns: u32,
    pub mismatch: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeBlockedDiagnostic {
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalNodeDiagnosticFact {
    pub label: String,
    pub severity: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDiagnosticPresentation {
    pub node_id: String,
    pub badges: Vec<NodeDiagnosticBadge>,
    pub success_claimed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDiagnosticBadge {
    pub label: String,
    pub message: String,
    pub severity: NodeDiagnosticSeverity,
    pub order: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeDiagnosticSeverity {
    Success,
    Info,
    Warning,
    Error,
    Unknown,
}

fn truncate_message(message: &str) -> String {
    if message.chars().count() <= MAX_DIAGNOSTIC_MESSAGE_CHARS {
        return message.to_string();
    }

    let mut truncated: String = message.chars().take(MAX_DIAGNOSTIC_MESSAGE_CHARS).collect();
    truncated.push('…');
    truncated
}

fn badge(
    label: impl Into<String>,
    message: impl Into<String>,
    severity: NodeDiagnosticSeverity,
    order: u16,
) -> NodeDiagnosticBadge {
    NodeDiagnosticBadge {
        label: label.into(),
        message: truncate_message(&message.into()),
        severity,
        order,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "external severity normalization allocates lowercase text through non-const string APIs"
    )
)]
fn parse_external_severity(severity: &str) -> NodeDiagnosticSeverity {
    match severity.trim().to_ascii_lowercase().as_str() {
        "success" | "ok" => NodeDiagnosticSeverity::Success,
        "info" | "running" => NodeDiagnosticSeverity::Info,
        "warning" | "warn" => NodeDiagnosticSeverity::Warning,
        "error" | "failed" => NodeDiagnosticSeverity::Error,
        _ => NodeDiagnosticSeverity::Unknown,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "badge construction allocates owned text and new execution states require explicit presentation semantics"
    )
)]
fn execution_badge(execution: NodeExecutionDiagnostic) -> NodeDiagnosticBadge {
    match execution {
        NodeExecutionDiagnostic::Successful => badge(
            "Execution",
            "last run succeeded",
            NodeDiagnosticSeverity::Success,
            SUCCESS_ORDER,
        ),
        NodeExecutionDiagnostic::Running => badge(
            "Running",
            "node is currently running",
            NodeDiagnosticSeverity::Info,
            RUNNING_ORDER,
        ),
        NodeExecutionDiagnostic::Failed => badge(
            "Execution failed",
            "last run failed",
            NodeDiagnosticSeverity::Error,
            SUCCESS_ORDER,
        ),
        NodeExecutionDiagnostic::Unknown => badge(
            "Execution unknown",
            "no execution report available",
            NodeDiagnosticSeverity::Unknown,
            UNKNOWN_ORDER,
        ),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "cache presentation appends owned badge data through non-const collection APIs"
    )
)]
fn append_cache_badge(badges: &mut Vec<NodeDiagnosticBadge>, cache: Option<NodeCacheDiagnostic>) {
    match cache {
        Some(NodeCacheDiagnostic::Hit) => badges.push(badge(
            "Cached",
            "output came from cache",
            NodeDiagnosticSeverity::Success,
            CACHE_ORDER,
        )),
        Some(NodeCacheDiagnostic::Miss) => badges.push(badge(
            "Cache miss",
            "output was recomputed",
            NodeDiagnosticSeverity::Info,
            CACHE_ORDER,
        )),
        Some(NodeCacheDiagnostic::Stale) => badges.push(badge(
            "Stale cache",
            "cached output is stale",
            NodeDiagnosticSeverity::Warning,
            CACHE_ORDER,
        )),
        None => badges.push(badge(
            "Cache unknown",
            "cache facts are unavailable",
            NodeDiagnosticSeverity::Unknown,
            CACHE_ORDER,
        )),
    }
}

fn append_validation_badge(
    badges: &mut Vec<NodeDiagnosticBadge>,
    validation: &Option<NodeValidationDiagnostic>,
) {
    match validation {
        Some(validation) if validation.report_available && validation.issue_count == 0 => {
            badges.push(badge(
                "Validation",
                "validation passed",
                NodeDiagnosticSeverity::Success,
                VALIDATION_ORDER,
            ));
        }
        Some(validation) if validation.report_available => badges.push(badge(
            "Validation issues",
            format!("{} validation issues", validation.issue_count),
            NodeDiagnosticSeverity::Error,
            VALIDATION_ORDER,
        )),
        _ => badges.push(badge(
            "Validation unknown",
            "validation report unavailable",
            NodeDiagnosticSeverity::Unknown,
            VALIDATION_ORDER,
        )),
    }
}

fn append_schema_badge(
    badges: &mut Vec<NodeDiagnosticBadge>,
    schema: &Option<NodeSchemaDiagnostic>,
) {
    match schema {
        Some(schema) if schema.mismatch => badges.push(badge(
            "Schema mismatch",
            format!(
                "expected {} columns, saw {}",
                schema.expected_columns, schema.actual_columns
            ),
            NodeDiagnosticSeverity::Error,
            SCHEMA_ORDER,
        )),
        Some(schema) => badges.push(badge(
            "Schema",
            format!("{} columns", schema.actual_columns),
            NodeDiagnosticSeverity::Info,
            SCHEMA_ORDER,
        )),
        None => badges.push(badge(
            "Schema unknown",
            "schema facts unavailable",
            NodeDiagnosticSeverity::Unknown,
            SCHEMA_ORDER,
        )),
    }
}

fn append_blocked_badge(
    badges: &mut Vec<NodeDiagnosticBadge>,
    blocked: &Option<NodeBlockedDiagnostic>,
) {
    if let Some(blocked) = blocked {
        let message = if blocked.reason.trim().is_empty() {
            "blocked for unknown reason".to_string()
        } else {
            blocked.reason.clone()
        };
        badges.push(badge(
            "Blocked",
            message,
            NodeDiagnosticSeverity::Warning,
            BLOCKED_ORDER,
        ));
    }
}

fn append_external_badges(
    badges: &mut Vec<NodeDiagnosticBadge>,
    external: &[ExternalNodeDiagnosticFact],
) {
    for fact in external {
        let severity = parse_external_severity(&fact.severity);
        let label = if fact.label.trim().is_empty() {
            "Unknown diagnostic"
        } else {
            fact.label.trim()
        };
        badges.push(badge(label, label, severity, EXTERNAL_ORDER));
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "badge severity aggregation uses iterator adapters unavailable through stable const APIs"
    )
)]
fn success_claimed(badges: &[NodeDiagnosticBadge]) -> bool {
    badges
        .iter()
        .any(|badge| badge.severity == NodeDiagnosticSeverity::Success)
        && !badges.iter().any(|badge| {
            matches!(
                badge.severity,
                NodeDiagnosticSeverity::Warning
                    | NodeDiagnosticSeverity::Error
                    | NodeDiagnosticSeverity::Unknown
            )
        })
}

/// Map node facts to deterministic ordered badge facts.
pub fn present_node_diagnostics(facts: NodeDiagnosticFacts) -> NodeDiagnosticPresentation {
    let mut badges = vec![execution_badge(facts.execution)];

    append_cache_badge(&mut badges, facts.cache);
    append_validation_badge(&mut badges, &facts.validation);
    append_schema_badge(&mut badges, &facts.schema);
    append_blocked_badge(&mut badges, &facts.blocked);

    if facts.dirty {
        badges.push(badge(
            "Dirty",
            "node has unrun edits",
            NodeDiagnosticSeverity::Warning,
            DIRTY_ORDER,
        ));
    }

    if facts.missing_input {
        badges.push(badge(
            "Missing input",
            "node is missing an input",
            NodeDiagnosticSeverity::Error,
            MISSING_INPUT_ORDER,
        ));
    }

    append_external_badges(&mut badges, &facts.external);
    badges.sort_by(|left, right| {
        left.order
            .cmp(&right.order)
            .then(left.label.cmp(&right.label))
            .then(left.message.cmp(&right.message))
    });

    NodeDiagnosticPresentation {
        node_id: facts.node_id,
        success_claimed: success_claimed(&badges),
        badges,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODE_ID: &str = "node-a";
    const ISSUE_COUNT: u32 = 4;
    const EXPECTED_COLUMNS: u32 = 5;
    const ACTUAL_COLUMNS: u32 = 3;

    fn base() -> NodeDiagnosticFacts {
        NodeDiagnosticFacts {
            node_id: NODE_ID.to_string(),
            execution: NodeExecutionDiagnostic::Successful,
            cache: Some(NodeCacheDiagnostic::Hit),
            dirty: false,
            validation: Some(NodeValidationDiagnostic {
                report_available: true,
                issue_count: 0,
            }),
            schema: Some(NodeSchemaDiagnostic {
                expected_columns: EXPECTED_COLUMNS,
                actual_columns: EXPECTED_COLUMNS,
                mismatch: false,
            }),
            missing_input: false,
            blocked: None,
            external: Vec::new(),
        }
    }

    fn labels(presentation: &NodeDiagnosticPresentation) -> Vec<String> {
        presentation
            .badges
            .iter()
            .map(|badge| badge.label.clone())
            .collect()
    }

    #[test]
    fn presents_successful_running_cached_dirty_validation_schema_missing_and_blocked_facts() {
        let success = present_node_diagnostics(base());
        assert!(success.success_claimed);
        assert!(labels(&success).contains(&"Execution".to_string()));
        assert!(labels(&success).contains(&"Cached".to_string()));

        let mut running = base();
        running.execution = NodeExecutionDiagnostic::Running;
        running.cache = Some(NodeCacheDiagnostic::Miss);
        running.dirty = true;
        running.validation = Some(NodeValidationDiagnostic {
            report_available: true,
            issue_count: ISSUE_COUNT,
        });
        running.schema = Some(NodeSchemaDiagnostic {
            expected_columns: EXPECTED_COLUMNS,
            actual_columns: ACTUAL_COLUMNS,
            mismatch: true,
        });
        running.missing_input = true;
        running.blocked = Some(NodeBlockedDiagnostic {
            reason: "waiting on upstream".to_string(),
        });

        let presentation = present_node_diagnostics(running);
        let labels = labels(&presentation);

        assert!(!presentation.success_claimed);
        assert!(labels.contains(&"Running".to_string()));
        assert!(labels.contains(&"Cache miss".to_string()));
        assert!(labels.contains(&"Dirty".to_string()));
        assert!(labels.contains(&"Validation issues".to_string()));
        assert!(labels.contains(&"Schema mismatch".to_string()));
        assert!(labels.contains(&"Missing input".to_string()));
        assert!(labels.contains(&"Blocked".to_string()));
    }

    #[test]
    fn malformed_or_missing_facts_do_not_claim_success() {
        let facts = NodeDiagnosticFacts {
            node_id: NODE_ID.to_string(),
            execution: NodeExecutionDiagnostic::Unknown,
            cache: Some(NodeCacheDiagnostic::Stale),
            dirty: false,
            validation: Some(NodeValidationDiagnostic {
                report_available: false,
                issue_count: 0,
            }),
            schema: None,
            missing_input: false,
            blocked: Some(NodeBlockedDiagnostic {
                reason: String::new(),
            }),
            external: vec![ExternalNodeDiagnosticFact {
                label: String::new(),
                severity: "nonsense".to_string(),
            }],
        };

        let presentation = present_node_diagnostics(facts);
        let labels = labels(&presentation);

        assert!(!presentation.success_claimed);
        assert!(labels.contains(&"Execution unknown".to_string()));
        assert!(labels.contains(&"Stale cache".to_string()));
        assert!(labels.contains(&"Validation unknown".to_string()));
        assert!(labels.contains(&"Schema unknown".to_string()));
        assert!(labels.contains(&"Blocked".to_string()));
        assert!(labels.contains(&"Unknown diagnostic".to_string()));
        assert!(presentation
            .badges
            .iter()
            .any(|badge| badge.severity == NodeDiagnosticSeverity::Unknown));
    }

    #[test]
    fn truncates_oversized_messages_and_orders_badges_deterministically() {
        let mut facts = base();
        facts.blocked = Some(NodeBlockedDiagnostic {
            reason: "x".repeat(MAX_DIAGNOSTIC_MESSAGE_CHARS.saturating_add(1)),
        });
        facts.dirty = true;

        let presentation = present_node_diagnostics(facts);
        let orders: Vec<u16> = presentation
            .badges
            .iter()
            .map(|badge| badge.order)
            .collect();
        let mut sorted_orders = orders.clone();
        sorted_orders.sort();

        assert_eq!(orders, sorted_orders);
        assert!(presentation
            .badges
            .iter()
            .any(|badge| badge.message.ends_with('…')));
    }
}
