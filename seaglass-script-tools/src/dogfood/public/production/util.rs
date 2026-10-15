use super::*;

pub(crate) fn read_file(repo_root: &std::path::Path, path: &'static str) -> Result<String> {
    sources::read_file(repo_root, path)
}

pub(crate) fn read_json(
    repo_root: &std::path::Path,
    path: &'static str,
) -> Result<serde_json::Value> {
    sources::read_json(repo_root, path)
}

pub(crate) fn string_set(value: Option<&serde_json::Value>) -> std::collections::BTreeSet<String> {
    value
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_string)
        .collect()
}

pub(crate) fn expected_set(values: &[&str]) -> std::collections::BTreeSet<String> {
    values.iter().copied().map(str::to_string).collect()
}
