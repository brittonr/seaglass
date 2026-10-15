use super::*;

pub(super) fn status_summary(
    summary: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    let connectors = fields::summary_connectors(summary)?;
    let mut out = String::new();
    out.push_str(BEGIN_STATUS_SUMMARY);
    out.push('\n');
    out.push_str(STATUS_SUMMARY_HEADER);
    out.push('\n');
    out.push_str(STATUS_SUMMARY_SEPARATOR);
    out.push('\n');
    for connector in connectors {
        out.push_str(&rows::status_summary(connector)?);
        out.push('\n');
    }
    out.push_str(END_STATUS_SUMMARY);
    Ok(out)
}

pub(super) fn evidence_live_gates(
    summary: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    debug_assert!(summary.is_object());
    debug_assert!(!BEGIN_EVIDENCE_LIVE_GATES.is_empty());

    let required_families = summary
        .get("required_evidence_families")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            "connector readiness summary missing required_evidence_families".to_string()
        })?;
    let connectors = fields::summary_connectors(summary)?;
    let mut out = String::new();
    out.push_str(BEGIN_EVIDENCE_LIVE_GATES);
    out.push('\n');
    out.push_str("Every connector entry must account for these evidence families before any production-support claim:\n\n");
    for (index, family) in required_families.iter().enumerate() {
        let family = family
            .as_str()
            .ok_or_else(|| "required evidence family entries must be strings".to_string())?;
        let ordinal = index
            .checked_add(FIRST_ORDINAL)
            .ok_or_else(|| "required evidence family ordinal overflowed".to_string())?;
        out.push_str(&format!("{ordinal}. {family}\n"));
    }
    out.push('\n');
    out.push_str("Support artifact availability is reported separately from production support. S3, HTTP/webhook, and Postgres support artifacts are supporting evidence for their bounded supported slices, but support bundles alone still do not create a production claim.\n\n");
    out.push_str("Default-off live network gates:\n\n");
    out.push_str("| Connector | Default live network gate |\n");
    out.push_str("| --- | --- |\n");
    for connector in connectors {
        let display_name = fields::required_str(connector, "display_name")?;
        out.push_str(&format!(
            "| {} | {} |\n",
            fields::escape_table_cell(display_name),
            fields::escape_table_cell(&rows::default_live_network(connector)?),
        ));
    }
    out.push_str(END_EVIDENCE_LIVE_GATES);
    Ok(out)
}

pub(super) fn unsupported_boundaries(
    summary: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    debug_assert!(summary.is_object());
    debug_assert!(!BEGIN_UNSUPPORTED_BOUNDARIES.is_empty());

    let connectors = fields::summary_connectors(summary)?;
    let mut out = String::new();
    out.push_str(BEGIN_UNSUPPORTED_BOUNDARIES);
    out.push('\n');
    out.push_str("1. **Public-production release profile:** connector-specific support is active only for bounded connector-local targets where `production_supported=true`; public-production remains unsupported-fail-closed until every public-production evidence family is ready and separately approved.\n");
    for connector in connectors {
        let display_name = fields::required_str(connector, "display_name")?;
        let state_boundaries = connector
            .get("state_boundaries")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| format!("{display_name} missing state_boundaries object"))?;
        if state_boundaries
            .get("public_production_ready")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            return Err(format!(
                "{display_name} unexpectedly marks public-production ready in connector matrix summary"
            ));
        }
        let public_status = state_boundaries
            .get("public_production_status")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| format!("{display_name} missing public_production_status"))?;
        if public_status != "unsupported-fail-closed" {
            return Err(format!(
                "{display_name} public-production status must remain unsupported-fail-closed"
            ));
        }
        let boundary_text = fields::string_array(connector, "unsupported_boundaries")?.join("; ");
        out.push_str(&format!(
            "2. **{} unsupported boundaries:** {}. Public-production status: `{public_status}`.\n",
            fields::escape_markdown_text(display_name),
            fields::escape_markdown_text(&boundary_text),
        ));
    }
    out.push_str("3. **Incremental-read summaries:**\n");
    for connector in connectors {
        let display_name = fields::required_str(connector, "display_name")?;
        let evidence_families = connector
            .get("evidence_families")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| format!("{display_name} missing evidence_families object"))?;
        let incremental = evidence_families
            .get("incremental-read-semantics")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| format!("{display_name} missing incremental-read-semantics evidence"))?;
        out.push_str(&format!(
            "   - **{}:** {}\n",
            fields::escape_markdown_text(display_name),
            fields::escape_markdown_text(incremental),
        ));
    }
    out.push_str("4. **DuckDB breadth:** local DuckDB is static-native/local-only; browser/Node DuckDB-Wasm and MotherDuck/remote DuckDB are separate planned runtime profiles with distinct authority/evidence requirements; no browser DuckDB-Wasm, MotherDuck, HTTPFS/S3, remote DuckDB, or extension-backed support exists yet.\n");
    out.push_str(END_UNSUPPORTED_BOUNDARIES);
    Ok(out)
}

pub(super) fn promotion_state(
    summary: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    let connectors = fields::summary_connectors(summary)?;
    let mut out = String::new();
    out.push_str(BEGIN_PROMOTION_STATE);
    out.push('\n');
    out.push_str(PROMOTION_STATE_HEADER);
    out.push('\n');
    out.push_str(PROMOTION_STATE_SEPARATOR);
    out.push('\n');
    for connector in connectors {
        out.push_str(&rows::promotion_state(connector)?);
        out.push('\n');
    }
    out.push_str(END_PROMOTION_STATE);
    Ok(out)
}

#[path = "rows.rs"]
mod rows;
