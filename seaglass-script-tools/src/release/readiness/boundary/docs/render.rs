use super::*;

pub(super) fn scope(source: &Source) -> Result<String> {
    rules::source(source)?;
    debug_assert_eq!(source.support_status, BOUNDED_SUPPORT_STATUS);
    debug_assert!(!source.connectors.is_empty());

    let boundary = &source.public_production_boundary;
    let mut out = String::new();
    out.push_str("# Release connector support scope\n\n");
    out.push_str(&source.intro);
    out.push_str("\n\n");
    out.push_str(&format!(
        "Status: **{}**. This is **not public production readiness**, not an SLA claim, and not a customer-release promotion. The `public-production` profile remains `{}` {}. Connector state is split into three separate states: {}, {}, and {}.\n\n",
        source.support_status,
        boundary.status,
        boundary.required_completion_rule,
        source.connector_state_boundary.eligibility_state,
        source.connector_state_boundary.support_state,
        source.connector_state_boundary.public_production_state,
    ));
    out.push_str("## Supported connector slices\n\n");
    out.push_str("| Connector | Supported slice | Evidence boundary | Default live access |\n");
    out.push_str("| --- | --- | --- | --- |\n");
    for connector in &source.connectors {
        out.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            connector.name,
            connector.supported_slice,
            connector.evidence_boundary,
            connector.default_live_access
        ));
    }
    out.push_str("\n## Public-production non-substitution rule\n\n");
    out.push_str(
        "Bounded connector support evidence does not satisfy public-production evidence families by itself. It does not replace:\n\n",
    );
    for replacement in &boundary.evidence_replacements {
        out.push_str(&format!("- {replacement};\n"));
    }
    out.push('\n');
    out.push_str(&format!(
        "{} remain separate from the public-production gate. They may be supporting inputs to a future review, but public-production remains `{}` until the dedicated public-production profile changes through a separate reviewed promotion. `eligible_for_promotion=true` may come from connector-specific checker acceptance, `production_supported=true` may come only from a reviewed connector support-label transition, and `public-production` readiness remains false unless the separate public-production gate passes.\n\n",
        sentence_subject_list(&boundary.non_substitution_inputs),
        boundary.status
    ));
    out.push_str("## Operator summary handoff\n\n");
    out.push_str(&source.operator_summary_handoff);
    out.push_str("\n\n");
    out.push_str("## Unsupported adjacent capabilities\n\n");
    out.push_str("Current connector support does not include these adjacent capabilities:\n\n");
    for connector in &source.connectors {
        out.push_str(&format!(
            "- {}: {}.\n",
            connector.unsupported_label, connector.unsupported_adjacent_capabilities
        ));
    }
    out.push_str("\n## Verification rails\n\n");
    out.push_str("Use these checks for release-boundary review:\n\n");
    out.push_str("```bash\n");
    for rail in &source.verification_rails {
        out.push_str(rail);
        out.push('\n');
    }
    out.push_str("```\n\n");
    out.push_str(&source.redaction_boundary);
    out.push('\n');
    Ok(out)
}
fn sentence_subject_list(inputs: &[String]) -> String {
    match inputs {
        [] => String::new(),
        [single] => single.clone(),
        [head @ .., tail] => format!("{}, and {tail}", head.join(", ")),
    }
}
