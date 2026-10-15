use super::*;

pub(super) fn check(repo_root: &std::path::Path) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(CHECKED_PATHS.contains(&THIS_GATE));
    debug_assert!(!PROFILE_MANIFEST.is_empty());

    let manifest = read_json(repo_root, PROFILE_MANIFEST)?;
    let Some(public) = manifest
        .get("profiles")
        .and_then(|profiles| profiles.get("public-production"))
    else {
        return Err(Error::MissingProfile);
    };

    if !repo_root.join(CHECKLIST_JSON).is_file() {
        return Err(Error::MissingChecklistJson);
    }
    if !repo_root.join(CHECKLIST_DOC).is_file() {
        return Err(Error::MissingChecklistDoc);
    }
    let checklist = read_json(repo_root, CHECKLIST_JSON)?;
    let evidence_family_count = profile::validate(public, &checklist)?;

    let evidence_sources = loaded::load_evidence_family_sources(repo_root)?;
    families::validate(&evidence_sources.as_inputs())?;

    let receipts = if repo_root.join(RECEIPT_FIXTURE_JSON).is_file() {
        Some(read_json(repo_root, RECEIPT_FIXTURE_JSON)?)
    } else {
        None
    };
    receipts::validate(&checklist, receipts.as_ref())?;

    let release_view_sources = loaded::load_view_sources(repo_root)?;
    readiness::validate(&release_view_sources.as_inputs(&checklist))?;

    Ok(Report {
        evidence_family_count,
        non_promoting_gate_count: NON_PROMOTING_GATES.len(),
    })
}
