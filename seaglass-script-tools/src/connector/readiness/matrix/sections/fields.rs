use super::*;

pub(super) fn read_doc(
    repo_root: &std::path::Path,
) -> crate::connector_script_checks::Result<String> {
    std::fs::read_to_string(repo_root.join(MATRIX_DOC_PATH))
        .map_err(|error| format!("could not read {MATRIX_DOC_PATH}: {error}"))
}

pub(super) fn summary_connectors(
    summary: &serde_json::Value,
) -> crate::connector_script_checks::Result<&Vec<serde_json::Value>> {
    summary
        .get("connectors")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "connector readiness summary missing connectors array".to_string())
}

pub(super) fn string_array<'a>(
    value: &'a serde_json::Value,
    field: &str,
) -> crate::connector_script_checks::Result<Vec<&'a str>> {
    value
        .get(field)
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| format!("connector readiness summary missing array {field}"))?
        .iter()
        .map(|item| {
            item.as_str().ok_or_else(|| {
                format!("connector readiness summary {field} entries must be strings")
            })
        })
        .collect()
}

pub(super) fn required_str<'a>(
    value: &'a serde_json::Value,
    field: &str,
) -> crate::connector_script_checks::Result<&'a str> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("connector readiness summary missing {field}"))
}

pub(super) fn required_bool(
    value: &serde_json::Value,
    field: &str,
) -> crate::connector_script_checks::Result<bool> {
    value
        .get(field)
        .and_then(serde_json::Value::as_bool)
        .ok_or_else(|| format!("connector readiness summary missing {field}"))
}

pub(super) fn yes_no(value: bool) -> &'static str {
    if value {
        "Yes"
    } else {
        "No"
    }
}

pub(super) fn escape_table_cell(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', " ")
}

pub(super) fn escape_markdown_text(value: &str) -> String {
    value.replace('\n', " ")
}
