use super::*;

pub(super) fn cross(repo_root: &std::path::Path, support_doc: &str) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(support_doc.is_char_boundary(support_doc.len()));

    let readme = read_repo_file(repo_root, README)?;
    if !readme.contains(SUPPORT_DOC) {
        return Err(Error::ReadmeMissingSupportLink);
    }

    let readiness = read_repo_file(repo_root, RELEASE_READINESS_DOC)?;
    if !readiness.contains("dogfood-supported-surface.md") {
        return Err(Error::ReadinessMissingSupportLink);
    }
    if !repo_root.join(READINESS_PROFILE_MANIFEST).exists() {
        return Err(Error::MissingProfileManifest);
    }
    if !support_doc.contains("dogfood-readiness-profiles.json") {
        return Err(Error::SupportMissingProfileManifestLink);
    }
    if !readiness.contains("scripts/check-dogfood-readiness-profile.sh") {
        return Err(Error::ReadinessMissingProfileChecker);
    }

    let rail_launcher = read_repo_file(repo_root, RELEASE_RAIL)?;
    let rail = release_rail_contract_text(repo_root, &rail_launcher)?;
    if !rail.contains("unsupported-surfaces: none for required dogfood promotion gates") {
        return Err(Error::ReleaseRailMissingUnsupportedNoneMarker);
    }
    if rail.contains("unsupported in this rail") {
        return Err(Error::ReleaseRailContainsStaleUnsupported);
    }
    if !rail.contains("Readiness promotion profile") {
        return Err(Error::ReleaseRailMissingReadinessProfile);
    }

    Ok(())
}

fn release_rail_contract_text(repo_root: &std::path::Path, rail_launcher: &str) -> Result<String> {
    debug_assert!(!repo_root.as_os_str().is_empty());

    let mut rail = rail_launcher.to_string();
    for source_path in RELEASE_RAIL_SOURCE_PATHS {
        rail.push('\n');
        rail.push_str(&read_repo_file(repo_root, source_path)?);
    }
    Ok(rail)
}
