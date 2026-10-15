use super::super::*;

pub(super) fn status_summary(
    connector: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    debug_assert!(connector.is_object());
    debug_assert!(!STATUS_SUMMARY_HEADER.is_empty());

    let display_name = fields::required_str(connector, "display_name")?;
    let family = fields::required_str(connector, "family")?;
    let status_label = fields::required_str(connector, "support_status")?;
    let adapter_status = fields::required_str(connector, "adapter_status")?;
    let authority_required = authority_required(connector)?;
    let default_live_network = default_live_network(connector)?;
    let evidence_state = evidence_state(connector)?;
    let boundary_text = fields::string_array(connector, "unsupported_boundaries")?.join("; ");
    Ok(format!(
        "| {} | {} | {} | {} | {} | {} | {} | {} |",
        fields::escape_table_cell(display_name),
        fields::escape_table_cell(family),
        fields::escape_table_cell(status_label),
        fields::escape_table_cell(adapter_status),
        fields::escape_table_cell(&authority_required),
        fields::escape_table_cell(&default_live_network),
        fields::escape_table_cell(&evidence_state),
        fields::escape_table_cell(&boundary_text),
    ))
}

pub(super) fn promotion_state(
    connector: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    debug_assert!(connector.is_object());
    debug_assert!(!PROMOTION_STATE_HEADER.is_empty());

    let display_name = fields::required_str(connector, "display_name")?;
    let production_label =
        fields::yes_no(fields::required_bool(connector, "production_supported")?);
    let promotion = connector
        .get("promotion")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| format!("{display_name} missing promotion object"))?;
    let eligible_for_promotion = fields::yes_no(
        promotion
            .get("eligible_for_promotion")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| format!("{display_name} missing promotion.eligible_for_promotion"))?,
    );
    let required_openspec = promotion
        .get("required_openspec")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("{display_name} missing promotion.required_openspec"))?;
    let boundary = promotion
        .get("blocked_reason")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("No blocker summary recorded.");
    let required_boundary = if required_openspec.starts_with("not-applicable") {
        boundary.to_string()
    } else {
        format!("`{required_openspec}`; {boundary}")
    };
    Ok(format!(
        "| {} | {} | {} | {} |",
        fields::escape_table_cell(display_name),
        production_label,
        eligible_for_promotion,
        fields::escape_table_cell(&required_boundary),
    ))
}

fn authority_required(
    connector: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    debug_assert!(connector.is_object());
    debug_assert!(!STATUS_SUMMARY_SEPARATOR.is_empty());

    let authority = connector
        .get("authority")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| "connector readiness summary missing authority object".to_string())?;
    let capabilities = authority
        .get("capabilities")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "connector readiness summary missing authority.capabilities".to_string())?;
    Ok(capabilities
        .iter()
        .map(|capability| {
            capability
                .as_str()
                .map(|value| format!("`{value}`"))
                .ok_or_else(|| {
                    "connector readiness summary capability must be a string".to_string()
                })
        })
        .collect::<crate::connector_script_checks::Result<Vec<_>>>()?
        .join(", "))
}

pub(super) fn default_live_network(
    connector: &serde_json::Value,
) -> crate::connector_script_checks::Result<String> {
    debug_assert!(connector.is_object());
    debug_assert!(!STATUS_SUMMARY_SEPARATOR.is_empty());

    let default_live_network = connector
        .get("default_live_network")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| {
            "connector readiness summary missing default_live_network object".to_string()
        })?;
    if default_live_network
        .get("enabled_by_default")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        return Ok("Yes".to_string());
    }
    let opt_in_env = default_live_network
        .get("opt_in_env")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| {
            "connector readiness summary missing default_live_network.opt_in_env".to_string()
        })?;
    if opt_in_env == "none" {
        Ok("No".to_string())
    } else {
        Ok(format!(
            "No; optional default-off `{opt_in_env}` harness only"
        ))
    }
}

fn evidence_state(connector: &serde_json::Value) -> crate::connector_script_checks::Result<String> {
    debug_assert!(connector.is_object());
    debug_assert!(!STATUS_SUMMARY_SEPARATOR.is_empty());

    let artifacts_object = connector
        .get("support_artifacts")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| {
            "connector readiness summary missing support_artifacts object".to_string()
        })?;
    let bundle_schema = artifacts_object
        .get("bundle_schema")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("connector-support-bundle/v1");
    let bundle_summary = if artifacts_object
        .get("available")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        format!("`{bundle_schema}` support bundle available")
    } else {
        format!("`{bundle_schema}` support bundle unavailable")
    };
    let evidence_families = connector
        .get("evidence_families")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| {
            "connector readiness summary missing evidence_families object".to_string()
        })?;
    let sorted = evidence_families
        .iter()
        .map(|(family, summary)| {
            summary
                .as_str()
                .map(|text| (family.as_str(), text))
                .ok_or_else(|| format!("evidence family {family} summary must be a string"))
        })
        .collect::<crate::connector_script_checks::Result<std::collections::BTreeMap<_, _>>>()?;
    let family_summaries = sorted
        .into_iter()
        .map(|(family, summary)| format!("{family}: {summary}"))
        .collect::<Vec<_>>()
        .join("; ");
    Ok(format!("{bundle_summary}; {family_summaries}"))
}
