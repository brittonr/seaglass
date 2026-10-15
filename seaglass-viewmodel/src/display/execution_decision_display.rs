//! Pure display model for execution decision reports.
//!
//! UI shells should render these rows instead of reconstructing execution
//! semantics from logs or executor internals.

use thiserror::Error;

use seaglass_runtime::executor_compat::{
    CacheStatusCode, DecisionReportMode, ExecutionDecisionReport, NodeActionCode, NodeDecision,
    NodeReasonCode, PlanOutcomeDecision,
};

/// Display-ready summary of a shared execution decision report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionReportView {
    pub mode_label: String,
    pub plan_label: String,
    pub node_rows: Vec<DecisionNodeView>,
    pub diagnostic_count: usize,
}

/// Display-ready row for one node decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionNodeView {
    pub node_id: String,
    pub action_label: String,
    pub reason_label: String,
    pub cache_label: String,
}

/// Error returned when a report cannot produce a useful UI summary.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DecisionReportDisplayError {
    #[error("execution decision report does not contain node decisions")]
    EmptyReport,
}

/// Functional core: convert a shared semantic report into display rows.
pub fn summarize_decision_report(
    report: &ExecutionDecisionReport,
) -> Result<DecisionReportView, DecisionReportDisplayError> {
    if report.nodes.is_empty() {
        return Err(DecisionReportDisplayError::EmptyReport);
    }

    Ok(DecisionReportView {
        mode_label: mode_label(report.mode).to_string(),
        plan_label: plan_label(&report.plan.outcome),
        node_rows: report.nodes.iter().map(node_view).collect(),
        diagnostic_count: report.diagnostics.len(),
    })
}

fn node_view(node: &NodeDecision) -> DecisionNodeView {
    DecisionNodeView {
        node_id: node.node_id.clone(),
        action_label: action_label(node.action).to_string(),
        reason_label: reason_label(node.reason).to_string(),
        cache_label: cache_label(node.cache.status).to_string(),
    }
}

fn mode_label(mode: DecisionReportMode) -> &'static str {
    match mode {
        DecisionReportMode::Preflight => "preflight",
        DecisionReportMode::Executed => "executed",
    }
}

fn plan_label(outcome: &PlanOutcomeDecision) -> String {
    match outcome {
        PlanOutcomeDecision::Supported => "supported".to_string(),
        PlanOutcomeDecision::SupportedWithBarriers => "supported with barriers".to_string(),
        PlanOutcomeDecision::Downgraded { reason } => format!("downgraded: {reason}"),
    }
}

fn action_label(action: NodeActionCode) -> &'static str {
    match action {
        NodeActionCode::WouldRun => "would run",
        NodeActionCode::Ran => "ran",
        NodeActionCode::Cached => "cached",
        NodeActionCode::Rejected => "rejected",
        NodeActionCode::NotReached => "not reached",
    }
}

fn reason_label(reason: NodeReasonCode) -> &'static str {
    match reason {
        NodeReasonCode::PreflightPlanned => "preflight planned",
        NodeReasonCode::ExecutionCompleted => "execution completed",
        NodeReasonCode::CacheHit => "cache hit",
        NodeReasonCode::NodeError => "node error",
        NodeReasonCode::ExecutionNotReached => "execution not reached",
    }
}

fn cache_label(status: CacheStatusCode) -> &'static str {
    match status {
        CacheStatusCode::Eligible => "eligible",
        CacheStatusCode::Hit => "hit",
        CacheStatusCode::Miss => "miss",
        CacheStatusCode::Bypassed => "bypassed",
        CacheStatusCode::NotApplicable => "not applicable",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_runtime::executor_compat::{
        CacheDecision, CacheReasonCode, CacheStatusCode, FactSourceDecision, FactSummary,
        InputProvenanceCode, MaterializationDecision, NodeDecision, NodeSinkDecision, PlanDecision,
        SchedulerDecision, SinkDecision, ValidationDecision, ValidationStatusCode,
    };

    const NODE_ID: &str = "node-a";
    const DIAGNOSTIC_COUNT: usize = 0;

    fn report_with_one_node() -> ExecutionDecisionReport {
        let mut report = ExecutionDecisionReport::empty(DecisionReportMode::Preflight);
        report.plan = PlanDecision {
            outcome: PlanOutcomeDecision::Supported,
            scheduler: SchedulerDecision::Sequential,
            sink: SinkDecision::Memory,
            materialization: MaterializationDecision::Checkpoint,
            fact_summary: FactSummary {
                first_input_file_size_source: FactSourceDecision::CallerSupplied,
                first_input_file_size_available: true,
                streaming_chunk_estimate_available: true,
                file_artifact_count: DIAGNOSTIC_COUNT,
            },
            ..PlanDecision::default()
        };
        report.nodes.push(NodeDecision {
            node_id: NODE_ID.to_string(),
            transformation_family: "RenameColumn".to_string(),
            action: NodeActionCode::WouldRun,
            reason: NodeReasonCode::PreflightPlanned,
            materialization: MaterializationDecision::Checkpoint,
            input_provenance: InputProvenanceCode::Original,
            validation: ValidationDecision {
                status: ValidationStatusCode::NotApplicable,
                error_count: DIAGNOSTIC_COUNT,
                warning_count: DIAGNOSTIC_COUNT,
            },
            cache: CacheDecision {
                status: CacheStatusCode::Eligible,
                reason: CacheReasonCode::EligibleForLookup,
                identity_fingerprint: Some("blake3:test".to_string()),
            },
            sink: NodeSinkDecision::MemoryOnly,
        });
        report
    }

    #[test]
    fn summarize_decision_report_builds_display_rows() {
        let view = summarize_decision_report(&report_with_one_node())
            .expect("non-empty report should summarize");

        assert_eq!(view.mode_label, "preflight");
        assert_eq!(view.plan_label, "supported");
        assert_eq!(view.node_rows.len(), 1);
        assert_eq!(view.node_rows[0].node_id, NODE_ID);
        assert_eq!(view.node_rows[0].action_label, "would run");
        assert_eq!(view.node_rows[0].reason_label, "preflight planned");
        assert_eq!(view.node_rows[0].cache_label, "eligible");
    }

    #[test]
    fn summarize_decision_report_rejects_empty_report() {
        let error = summarize_decision_report(&ExecutionDecisionReport::empty(
            DecisionReportMode::Preflight,
        ))
        .expect_err("empty report should not render as useful UI");

        assert_eq!(error, DecisionReportDisplayError::EmptyReport);
    }
}
