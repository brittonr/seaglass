use super::*;

pub(super) fn validate_supported_children(repo_root: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!CHILDREN.is_empty());

    let manifest = io::read_profiles(repo_root)?;
    let excluded_child_gate_names = CHILDREN
        .iter()
        .filter(|child| {
            manifest
                .profiles
                .get(**child)
                .map(|profile| profile.status.as_str() != "supported")
                .unwrap_or(true)
        })
        .map(|child| (*child).to_string())
        .collect::<Vec<_>>();
    if excluded_child_gate_names.is_empty() {
        Ok(())
    } else {
        Err(Error::UnsupportedChildren {
            children: excluded_child_gate_names,
        })
    }
}
