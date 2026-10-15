const MODEL_TITLE: &str = "# Full test harness rail-selection model";
const REPORT_TITLE: &str = "# Full test harness rail-selection report";
const GENERATED_WARNING_LABEL: &str = "generated-scope-warning";
const EMPTY_VALUE: &str = "<none>";

pub fn model_markdown(model: &super::model::RailSelectionModel) -> String {
    debug_assert!(!MODEL_TITLE.is_empty());
    let mut lines = Vec::new();
    lines.push(MODEL_TITLE.to_string());
    lines.push(String::new());
    lines.push(format!(
        "- {GENERATED_WARNING_LABEL}: {}",
        model.generated_scope_warning
    ));
    lines.push(format!("- rail-count: {}", model.rails.len()));
    lines.push(String::new());
    lines.push("## Rails".to_string());
    lines.push(String::new());

    for rail in &model.rails {
        lines.push(format!("### {} / {}", rail.owner_area, rail.rail_name));
        lines.push(format!("- owner-area: `{}`", rail.owner_area));
        lines.push(format!("- kind: `{}`", rail.kind));
        lines.push(format!("- default-local: `{}`", rail.default_local));
        lines.push(format!("- scope: `{}`", rail.scope_label));
        lines.push(format!("- scope-warning: {}", rail.scope_warning));
        lines.push(format!("- command: `{}`", rail.command));
        lines.push("- evidence:".to_string());
        if rail.evidence_paths.is_empty() {
            lines.push(format!("  - {EMPTY_VALUE}"));
        } else {
            for path in &rail.evidence_paths {
                lines.push(format!("  - `{path}`"));
            }
        }
        lines.push(String::new());
    }

    lines.join("\n")
}

pub fn report_markdown(model: &super::model::RailSelectionModel) -> String {
    debug_assert!(!REPORT_TITLE.is_empty());
    let mut lines = Vec::new();
    lines.push(REPORT_TITLE.to_string());
    lines.push(String::new());
    lines.push("- status: `PASS`".to_string());
    lines.push(format!("- warning: {}", model.generated_scope_warning));
    lines.push(String::new());
    lines.push("## Executable selections".to_string());
    lines.push(String::new());

    for rail in &model.rails {
        lines.push(format!("### {}", rail.rail_name));
        lines.push(format!("- owner-area: `{}`", rail.owner_area));
        lines.push(format!("- coverage-kind: `{}`", rail.kind));
        lines.push(format!("- scope: `{}`", rail.scope_label));
        lines.push(format!("- default-local: `{}`", rail.default_local));
        lines.push(format!("- executable-command: `{}`", rail.command));
        lines.push(format!("- scope-warning: {}", rail.scope_warning));
        lines.push("- evidence-paths:".to_string());
        if rail.evidence_paths.is_empty() {
            lines.push(format!("  - {EMPTY_VALUE}"));
        } else {
            for path in &rail.evidence_paths {
                lines.push(format!("  - `{path}`"));
            }
        }
        lines.push(String::new());
    }

    lines.push("## Readiness boundary".to_string());
    lines.push(String::new());
    lines.push("Generated selections are advisory or scoped unless a named release-readiness rail actually runs the corresponding gate. Do not claim full workspace, dogfood, public-production, or live-service readiness from a package, area, browser, visual, live, or advisory subset.".to_string());
    lines.push(String::new());
    lines.join("\n")
}
