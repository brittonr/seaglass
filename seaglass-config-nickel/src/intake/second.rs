#[derive(Clone, Copy)]
struct CustomsRule(&'static str);

#[derive(Clone, Copy)]
struct FixturePath(&'static str);

#[derive(Clone, Copy)]
struct Remediation(&'static str);

fn reject_blank(
    candidate: &CustomsCandidateFacts,
    value: &'static str,
    rule: CustomsRule,
    fixture_path: FixturePath,
) -> Result<(), CustomsDiagnostic> {
    if value.trim().is_empty() {
        return Err(diagnostic(
            candidate,
            rule,
            fixture_path,
            Remediation("fill required customs metadata"),
        ));
    }
    Ok(())
}

fn reject_unsafe_repo_path(
    candidate: &CustomsCandidateFacts,
    path: &'static str,
    rule: CustomsRule,
) -> Result<(), CustomsDiagnostic> {
    if path.starts_with('/') || path.contains("..") || path.contains('\\') {
        return Err(diagnostic(
            candidate,
            rule,
            FixturePath(path),
            Remediation("use a repository-relative path without parent traversal"),
        ));
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn reject_unsupported_class(candidate: &CustomsCandidateFacts) -> Result<(), CustomsDiagnostic> {
    if candidate.artifact_class != CLASS_GENERATED_CONTRACT
        && candidate.artifact_class != CLASS_RAIL_MANIFEST
    {
        return Err(diagnostic(
            candidate,
            CustomsRule("artifact_class"),
            FixturePath(candidate.artifact_path),
            Remediation("select an admitted customs artifact class"),
        ));
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn reject_unsupported_support_label(
    candidate: &CustomsCandidateFacts,
) -> Result<(), CustomsDiagnostic> {
    if candidate.support_label != SUPPORT_METADATA_ONLY
        && candidate.support_label != SUPPORT_DEFAULT_LOCAL
        && candidate.support_label != "experimental"
    {
        return Err(diagnostic(
            candidate,
            CustomsRule("support_label"),
            FixturePath(candidate.artifact_path),
            Remediation("do not claim runtime/public support from customs admission"),
        ));
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn reject_unsupported_import_scope(
    candidate: &CustomsCandidateFacts,
) -> Result<(), CustomsDiagnostic> {
    if candidate.allowed_import_scope != IMPORT_SCOPE_NONE
        && candidate.allowed_import_scope != IMPORT_SCOPE_REPO_RELATIVE
    {
        return Err(diagnostic(
            candidate,
            CustomsRule("allowed_import_scope"),
            FixturePath(candidate.artifact_path),
            Remediation("limit imports to none or repository-relative scope"),
        ));
    }
    Ok(())
}

fn reject_empty_paths(
    candidate: &CustomsCandidateFacts,
    paths: &'static [&'static str],
    rule: CustomsRule,
) -> Result<(), CustomsDiagnostic> {
    if paths.is_empty() {
        return Err(diagnostic(
            candidate,
            rule,
            FixturePath(candidate.artifact_path),
            Remediation("add required customs evidence"),
        ));
    }
    for &path in paths {
        reject_blank(candidate, path, rule, FixturePath(candidate.artifact_path))?;
        reject_unsafe_repo_path(candidate, path, rule)?;
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn reject_oversized_artifact(candidate: &CustomsCandidateFacts) -> Result<(), CustomsDiagnostic> {
    if candidate.declared_size_bytes > MAX_SELECTED_ARTIFACT_SIZE_BYTES {
        return Err(diagnostic(
            candidate,
            CustomsRule("declared_size_bytes"),
            FixturePath(candidate.artifact_path),
            Remediation("split or shrink oversized customs artifacts before promotion"),
        ));
    }
    Ok(())
}

fn reject_secret_or_authority_material(
    candidate: &CustomsCandidateFacts,
) -> Result<(), CustomsDiagnostic> {
    if candidate.contains_secret_or_authority_material {
        return Err(diagnostic(
            candidate,
            CustomsRule("secret_or_authority_material"),
            FixturePath(candidate.artifact_path),
            Remediation("remove secrets, credentials, and unbounded authority before customs admission"),
        ));
    }
    Ok(())
}

fn reject_missing_freshness_job(
    candidate: &CustomsCandidateFacts,
) -> Result<(), CustomsDiagnostic> {
    if candidate.freshness_job.is_none() {
        return Err(diagnostic(
            candidate,
            CustomsRule("freshness_job"),
            FixturePath(candidate.artifact_path),
            Remediation("link generated artifacts to a deterministic freshness rail"),
        ));
    }
    Ok(())
}

fn diagnostic(
    candidate: &CustomsCandidateFacts,
    rule: CustomsRule,
    fixture_path: FixturePath,
    remediation: Remediation,
) -> CustomsDiagnostic {
    CustomsDiagnostic {
        artifact_id: candidate.artifact_id,
        artifact_class: candidate.artifact_class,
        rule: rule.0,
        contract_family: candidate.contract_family,
        fixture_path: fixture_path.0,
        remediation: remediation.0,
    }
}
