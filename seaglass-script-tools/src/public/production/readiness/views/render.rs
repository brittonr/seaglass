use super::*;

pub(super) fn markdown(plan: &Plan) -> Result<String> {
    rules::canonical(plan)?;
    debug_assert_eq!(plan.profile, PUBLIC_PRODUCTION_PROFILE);
    debug_assert!(!plan.evidence_families.is_empty());

    let mut out = String::new();
    out.push_str("# Public-production readiness plan\n\n");
    out.push_str("This plan starts public-production readiness work without promoting Seaglass. It is a public production boundary artifact, not a support claim. The machine-readable source is [`public-production-readiness-plan.ncl`](public-production-readiness-plan.ncl). The public-production boundary checker treats that Nickel file as the canonical readiness-family source and fails closed if this Markdown view or the JSON readiness view drops required families, artifact paths, profile guards, or fail-closed markers.\n\n");
    out.push_str("Status: **planning only**. `public-production` remains `unsupported-fail-closed`, `required_by_default=false`, and `gate=null`. A separate reviewed promotion change is required before any public-production, SLA, or customer-release support claim can change.\n\n");
    out.push_str("## Target revision rule\n\n");
    out.push_str(&format!(
        "{} Stale, cross-revision, dogfood-only, default-local, optional-expensive, connector-production, staging-only, synthetic-only, local/container-only, support-bundle-only, or assembler-only artifacts do not mark a family ready.\n\n",
        plan.target_revision_rule.replace(
            " before a separate promotion change may update support.",
            "."
        )
    ));
    out.push_str("Artifact paths below are unshipped, operator-supplied evidence conventions, not links to distributed files. No reviewed production evidence is included in this public checkout; all families, including support/SLA policy, remain not-ready.\n\n");
    out.push_str("## Redaction rule\n\n");
    out.push_str(&format!(
        "Repo-owned public-production evidence must use {}. Do not check in {}.\n\n",
        plan.redaction_policy.repo_owned_evidence,
        disallow_list(&plan.redaction_policy.forbidden_repo_material)
    ));
    out.push_str("## Evidence-family readiness map\n\n");
    out.push_str("| Family | Current status | Owner intake | Artifact paths | Checker status | Blocker status | Closeout verification |\n");
    out.push_str("| --- | --- | --- | --- | --- | --- | --- |\n");
    for family in &plan.evidence_families {
        out.push_str(&format!(
            "| `{}` | {} | `{}` | {} | {} | {} | {} |\n",
            family.id,
            family.current_status,
            family.owner_intake,
            family
                .artifact_paths
                .iter()
                .map(|path| format!("`{path}`"))
                .collect::<Vec<_>>()
                .join("; "),
            checker_status_label(&family.checker_status),
            family.blocker_status,
            family.closeout_verification,
        ));
    }
    out.push_str("\n## Non-substitution inputs\n\n");
    out.push_str(&format!(
        "These inputs may support future review, but none can satisfy the public-production gate by themselves: {} evidence.\n\n",
        english_list(&plan.non_substitution_inputs)
    ));
    out.push_str("## Next work\n\n");
    out.push_str("1. Supply reviewed support/SLA policy evidence with target-revision freshness.\n");
    out.push_str("2. Supply reviewed, redacted, target-revision evidence family by family; historical drafts are not distributed.\n");
    out.push_str("3. Keep `public-production` fail-closed until every family is complete and a separate promotion change updates the support claim.\n");
    Ok(out)
}

pub(super) fn json(plan: &Plan) -> Result<String> {
    rules::canonical(plan)?;
    debug_assert_eq!(plan.profile, PUBLIC_PRODUCTION_PROFILE);
    debug_assert!(!REQUIRED_ARTIFACT_FIELDS.is_empty());

    let view = ChecklistView {
        profile: plan.profile.clone(),
        status: plan.profile_guard.public_production_status.clone(),
        scope: "Public production/SLA/customer-release readiness is not inferred from dogfood readiness.".to_string(),
        non_promoting: true,
        required_evidence_status: REQUIRED_EVIDENCE_STATUS.to_string(),
        receipt_requirements: RECEIPT_REQUIREMENTS.iter().map(|value| (*value).to_string()).collect(),
        evidence_families: plan
            .evidence_families
            .iter()
            .map(checklist_family_from_canonical)
            .collect(),
        required_artifact_fields: REQUIRED_ARTIFACT_FIELDS
            .iter()
            .map(|value| (*value).to_string())
            .collect(),
    };
    let mut rendered = serde_json::to_string_pretty(&view).map_err(|error| Error::RenderJson {
        message: error.to_string(),
    })?;
    rendered.push('\n');
    Ok(rendered)
}
fn checklist_family_from_canonical(family: &EvidenceFamily) -> ChecklistFamily {
    ChecklistFamily {
        id: family.id.clone(),
        status: checklist_status(family),
        description: family.blocker_status.clone(),
        required_artifact_fields: REQUIRED_ARTIFACT_FIELDS
            .iter()
            .map(|value| (*value).to_string())
            .collect(),
        owner: family.owner_intake.clone(),
        environment: PUBLIC_PRODUCTION_PROFILE.to_string(),
        artifact_paths: family.artifact_paths.clone(),
        rollback_context: rollback_context(family),
        freshness_policy: family.target_revision_freshness.clone(),
    }
}

fn checklist_status(family: &EvidenceFamily) -> String {
    if family.current_status == "ready" || family.current_status == "ready-but-recheck-required" {
        READY_STATUS.to_string()
    } else {
        NOT_READY_STATUS.to_string()
    }
}

fn rollback_context(family: &EvidenceFamily) -> String {
    format!(
        "Keep public-production unsupported-fail-closed unless every public-production evidence family is complete for the target revision; {} evidence does not substitute.",
        english_list(&family.non_substitution)
    )
}

fn checker_status_label(status: &str) -> String {
    status.replace(
        "positive-and-negative-fixtures-present",
        "positive-and-negative fixtures present",
    )
}

fn english_list(values: &[String]) -> String {
    match values {
        [] => String::new(),
        [single] => single.clone(),
        [head @ .., tail] => format!("{}, and {tail}", head.join(", ")),
    }
}

fn disallow_list(values: &[String]) -> String {
    match values {
        [] => String::new(),
        [single] => single.clone(),
        [head @ .., tail] => format!("{}, or {tail}", head.join(", ")),
    }
}
