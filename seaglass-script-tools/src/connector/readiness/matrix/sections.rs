const MATRIX_DOC_PATH: &str = "docs/connector-readiness-matrix.md";
const BEGIN_STATUS_SUMMARY: &str = "<!-- BEGIN GENERATED: connector-readiness-status-summary -->";
const END_STATUS_SUMMARY: &str = "<!-- END GENERATED: connector-readiness-status-summary -->";
const BEGIN_EVIDENCE_LIVE_GATES: &str =
    "<!-- BEGIN GENERATED: connector-readiness-evidence-live-gates -->";
const END_EVIDENCE_LIVE_GATES: &str =
    "<!-- END GENERATED: connector-readiness-evidence-live-gates -->";
const BEGIN_UNSUPPORTED_BOUNDARIES: &str =
    "<!-- BEGIN GENERATED: connector-readiness-unsupported-boundaries -->";
const END_UNSUPPORTED_BOUNDARIES: &str =
    "<!-- END GENERATED: connector-readiness-unsupported-boundaries -->";
const BEGIN_PROMOTION_STATE: &str = "<!-- BEGIN GENERATED: connector-readiness-promotion-state -->";
const END_PROMOTION_STATE: &str = "<!-- END GENERATED: connector-readiness-promotion-state -->";
const STATUS_SUMMARY_HEADER: &str = "| Connector | Family | Support status | Adapter status | Authority required | Default live network? | Evidence state | Unsupported boundaries |";
const STATUS_SUMMARY_SEPARATOR: &str = "| --- | --- | --- | --- | --- | --- | --- | --- |";
const PROMOTION_STATE_HEADER: &str = "| Connector | Production supported? | Eligible for promotion? | Required OpenSpec / boundary |";
const PROMOTION_STATE_SEPARATOR: &str = "| --- | --- | --- | --- |";
const FIRST_ORDINAL: usize = 1;

pub fn check(repo_root: &std::path::Path) -> crate::connector_script_checks::Result<()> {
    let matrix_doc = fields::read_doc(repo_root)?;
    let summary = crate::connector_script_checks::readiness_summary_json(repo_root)?;
    validate(&matrix_doc, &summary)
}

pub fn write(repo_root: &std::path::Path) -> crate::connector_script_checks::Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!MATRIX_DOC_PATH.is_empty());

    let matrix_doc = fields::read_doc(repo_root)?;
    let summary = crate::connector_script_checks::readiness_summary_json(repo_root)?;
    let rendered_status = render_status_summary_block(&summary)?;
    let with_status = markers::replace(markers::Replacement {
        matrix_doc: &matrix_doc,
        begin_marker: BEGIN_STATUS_SUMMARY,
        end_marker: END_STATUS_SUMMARY,
        rendered: &rendered_status,
    })?;
    let rendered_evidence_live = render_evidence_live_gates_block(&summary)?;
    let with_evidence_live = markers::replace(markers::Replacement {
        matrix_doc: &with_status,
        begin_marker: BEGIN_EVIDENCE_LIVE_GATES,
        end_marker: END_EVIDENCE_LIVE_GATES,
        rendered: &rendered_evidence_live,
    })?;
    let rendered_boundaries_block = render_unsupported_boundaries_block(&summary)?;
    let with_boundaries_block = markers::replace(markers::Replacement {
        matrix_doc: &with_evidence_live,
        begin_marker: BEGIN_UNSUPPORTED_BOUNDARIES,
        end_marker: END_UNSUPPORTED_BOUNDARIES,
        rendered: &rendered_boundaries_block,
    })?;
    let rendered_promotion = render_promotion_state_block(&summary)?;
    let updated = markers::replace(markers::Replacement {
        matrix_doc: &with_boundaries_block,
        begin_marker: BEGIN_PROMOTION_STATE,
        end_marker: END_PROMOTION_STATE,
        rendered: &rendered_promotion,
    })?;
    std::fs::write(repo_root.join(MATRIX_DOC_PATH), updated)
        .map_err(|error| format!("could not write {MATRIX_DOC_PATH}: {error}"))
}

pub fn validate(
    matrix_doc: &str,
    summary: &serde_json::Value,
) -> crate::connector_script_checks::Result<()> {
    debug_assert!(summary.is_object());
    debug_assert!(!BEGIN_STATUS_SUMMARY.is_empty());

    let actual_status = markers::extract(markers::Search {
        matrix_doc,
        begin_marker: BEGIN_STATUS_SUMMARY,
        end_marker: END_STATUS_SUMMARY,
    })?;
    let expected_status = render_status_summary_block(summary)?;
    if actual_status != expected_status {
        return Err(
            "connector readiness matrix generated status-summary section drift".to_string(),
        );
    }
    let actual_evidence_live = markers::extract(markers::Search {
        matrix_doc,
        begin_marker: BEGIN_EVIDENCE_LIVE_GATES,
        end_marker: END_EVIDENCE_LIVE_GATES,
    })?;
    let expected_evidence_live = render_evidence_live_gates_block(summary)?;
    if actual_evidence_live != expected_evidence_live {
        return Err(
            "connector readiness matrix generated evidence/live-gates section drift".to_string(),
        );
    }
    let actual_boundaries_block = markers::extract(markers::Search {
        matrix_doc,
        begin_marker: BEGIN_UNSUPPORTED_BOUNDARIES,
        end_marker: END_UNSUPPORTED_BOUNDARIES,
    })?;
    let expected_boundaries_block = render_unsupported_boundaries_block(summary)?;
    if actual_boundaries_block != expected_boundaries_block {
        return Err(
            "connector readiness matrix generated unsupported-boundaries section drift".to_string(),
        );
    }
    let actual_promotion = markers::extract(markers::Search {
        matrix_doc,
        begin_marker: BEGIN_PROMOTION_STATE,
        end_marker: END_PROMOTION_STATE,
    })?;
    let expected_promotion = render_promotion_state_block(summary)?;
    if actual_promotion != expected_promotion {
        return Err(
            "connector readiness matrix generated promotion-state section drift".to_string(),
        );
    }
    Ok(())
}

pub fn render_status_summary_block(
    summary: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    blocks::status_summary(summary)
}

pub fn render_evidence_live_gates_block(
    summary: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    blocks::evidence_live_gates(summary)
}

pub fn render_unsupported_boundaries_block(
    summary: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    blocks::unsupported_boundaries(summary)
}

pub fn render_promotion_state_block(
    summary: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    blocks::promotion_state(summary)
}

#[path = "sections/blocks.rs"]
mod blocks;
#[path = "sections/fields.rs"]
mod fields;
#[path = "sections/markers.rs"]
mod markers;

#[cfg(test)]
#[path = "sections/tests.rs"]
mod tests;
