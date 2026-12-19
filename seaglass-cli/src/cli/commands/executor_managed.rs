//! Executor-managed transformations declared outside the transformation registry.
//!
//! `Export`, `ConditionalSplit`, `RenameColumn`, `RemoveColumn`, and
//! `ReorderColumns` operate on whole datasets or external I/O, so neither
//! `contracts` nor `list-transformations` can see them in registry metadata.

/// One executor-managed transformation and its parameter contract.
pub struct ExecutorManagedTransform {
    /// Canonical transformation name.
    pub name: &'static str,
    /// What the transformation's `column` field must contain.
    pub column_hint: &'static str,
    /// Short human-readable purpose.
    pub description: &'static str,
    /// `(name, type, required)` parameter contract.
    pub parameters: &'static [(&'static str, &'static str, bool)],
}

/// Every executor-managed transformation, in listing order.
pub const EXECUTOR_MANAGED_TRANSFORMS: &[ExecutorManagedTransform] = &[
    ExecutorManagedTransform {
        name: "RenameColumn",
        column_hint: "column = source column",
        description: "Rename a column",
        parameters: &[("new_name", "String", true)],
    },
    ExecutorManagedTransform {
        name: "RemoveColumn",
        column_hint: "column = \"*\"",
        description: "Drop one or more columns",
        parameters: &[(
            "columns",
            "JSON array or comma-separated list of column names",
            true,
        )],
    },
    ExecutorManagedTransform {
        name: "ReorderColumns",
        column_hint: "column = \"*\"",
        description: "Move columns to the front in a given order",
        parameters: &[(
            "column_order",
            "JSON array or comma-separated list of column names",
            true,
        )],
    },
    ExecutorManagedTransform {
        name: "Export",
        column_hint: "column = \"*\"",
        description: "Write the frame to a side file",
        parameters: &[
            ("output_path", "String", true),
            (
                "format",
                "csv | excel | json | parquet (default: csv)",
                false,
            ),
            (
                "csv_delimiter",
                "String (required when format is csv)",
                false,
            ),
            ("overwrite", "Boolean (default: false)", false),
            ("max_rows", "Positive integer (sink row limit)", false),
            ("max_columns", "Positive integer (sink column limit)", false),
            (
                "max_schema_fields",
                "Positive integer (sink schema-field limit)",
                false,
            ),
            (
                "max_estimated_bytes",
                "Positive integer (sink byte limit)",
                false,
            ),
        ],
    },
    ExecutorManagedTransform {
        name: "ConditionalSplit",
        column_hint: "column = \"*\"",
        description: "Route rows to matched and unmatched outputs",
        parameters: &[
            ("condition", "String (or params.where_clause)", true),
            ("label_matched", "String (display label)", false),
            ("label_unmatched", "String (display label)", false),
        ],
    },
];

/// Check required parameters for executor-managed transformations.
///
/// Registry metadata does not hold these transforms, so `--validate-contracts`
/// would otherwise accept a `RenameColumn` that fails during execution.
pub fn contract_violations(
    pipeline_json: &serde_json::Value,
) -> Vec<seaglass_config_nickel::contract_validation::ContractViolation> {
    debug_assert_ne!(EXECUTOR_MANAGED_TRANSFORMS.len(), 0);
    let mut violations = Vec::new();
    let Some(nodes) = pipeline_json
        .get("pipeline")
        .and_then(|nodes| nodes.as_array())
    else {
        return violations;
    };
    for node in nodes {
        let node_id = node
            .get("id")
            .and_then(|id| id.as_str())
            .unwrap_or("unknown");
        let Some(transforms) = node
            .get("transformations")
            .and_then(|transformations| transformations.as_array())
        else {
            continue;
        };
        for transform in transforms {
            collect_transform_violations(node_id, transform, &mut violations);
        }
    }
    debug_assert!(violations.len() <= 100_000);
    violations
}

fn collect_transform_violations(
    node_id: &str,
    transform: &serde_json::Value,
    violations: &mut Vec<seaglass_config_nickel::contract_validation::ContractViolation>,
) {
    use seaglass_config_nickel::contract_validation::ContractViolation;
    debug_assert_ne!(node_id, "");
    let Some(type_name) = transform.get("type").and_then(|kind| kind.as_str()) else {
        return;
    };
    let Some(spec) = EXECUTOR_MANAGED_TRANSFORMS
        .iter()
        .find(|spec| spec.name == type_name)
    else {
        return;
    };
    if transform
        .get("enabled")
        .and_then(serde_json::Value::as_bool)
        == Some(false)
    {
        return;
    }
    let params = transform
        .get("params")
        .and_then(|params| params.as_object());
    for (name, _param_type, required) in spec.parameters {
        if !required {
            continue;
        }
        let supplied = |key: &str| {
            params.is_some_and(|params| params.get(key).is_some_and(|value| !value.is_null()))
        };
        let via_where_clause =
            *name == CONDITION_PARAMETER && supplied(SPLIT_WHERE_CLAUSE_PARAMETER);
        if supplied(name) || via_where_clause {
            continue;
        }
        violations.push(ContractViolation {
            node_id: node_id.to_string(),
            transformation: type_name.to_string(),
            parameter: (*name).to_string(),
            message: format!("required parameter '{name}' is missing"),
        });
    }
    violations.extend(unknown_parameter_violations(node_id, type_name, params));
    violations.extend(blank_required_string_violations(node_id, type_name, params));
    if type_name == EXPORT_TRANSFORM {
        violations.extend(export_delimiter_violation(node_id, params));
        violations.extend(export_format_violation(node_id, params));
        violations.extend(export_overwrite_violation(node_id, params));
        violations.extend(export_output_path_violation(node_id, params));
        violations.extend(export_limit_violations(node_id, params));
    }
    debug_assert_ne!(type_name, "");
}

/// Parameter name that `ConditionalSplit` may also supply as `params.where_clause`.
const CONDITION_PARAMETER: &str = "condition";
/// The `ConditionalSplit` parameter the executor reads before `condition`.
const SPLIT_WHERE_CLAUSE_PARAMETER: &str = "where_clause";

/// The executor-managed transformation whose CSV output needs a delimiter.
const EXPORT_TRANSFORM: &str = "Export";
/// The executor-managed transformation that also reads `params.where_clause`.
const SPLIT_TRANSFORM: &str = "ConditionalSplit";
/// `Export` parameter naming the output format.
const EXPORT_FORMAT_PARAMETER: &str = "format";
/// Format `Export` writes when `format` is omitted.
const EXPORT_DEFAULT_FORMAT: &str = "csv";
/// `Export` parameter naming the CSV delimiter.
const EXPORT_DELIMITER_PARAMETER: &str = "csv_delimiter";
/// `Export` parameter naming the destination overwrite policy.
const EXPORT_OVERWRITE_PARAMETER: &str = "overwrite";
/// `Export` parameter naming the file the transformation writes.
const EXPORT_OUTPUT_PATH_PARAMETER: &str = "output_path";

/// Check that an `Export` output path passes the static policy checks.
///
/// `output_path` was checked only when the transformation ran, so a traversal or absolute
/// path failed the run as an execution error (exit 4) while `validate` said OK. The pure
/// checks (empty, absolute, `..`, rooted, must name a file) need no filesystem access; a
/// path that names an existing directory is still reported at execution time.
fn export_output_path_violation(
    node_id: &str,
    params: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Option<seaglass_config_nickel::contract_validation::ContractViolation> {
    use seaglass_config_nickel::contract_validation::ContractViolation;
    use seaglass_runtime::executor_compat::validate_relative_output_path;
    debug_assert_ne!(node_id, "");
    debug_assert_ne!(EXPORT_OUTPUT_PATH_PARAMETER, "");

    let output_path = params
        .and_then(|params| params.get(EXPORT_OUTPUT_PATH_PARAMETER))
        .and_then(serde_json::Value::as_str)?;
    let path = std::path::Path::new(output_path);
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    let parent_is_file = parent.is_some_and(std::path::Path::is_file);
    let parent_escapes = parent
        .and_then(|parent| {
            let root = std::env::current_dir().ok()?.canonicalize().ok()?;
            let canonical = root.join(parent).canonicalize().ok()?;
            Some(!canonical.starts_with(&root))
        })
        .unwrap_or(false);
    let message = match validate_relative_output_path(output_path) {
        Ok(_) if path.is_dir() => "output path is a directory".to_string(),
        Ok(_) if parent_escapes => {
            "Output path rejected by policy: output path escapes the allowed output root"
                .to_string()
        }
        Ok(_) if parent_is_file => {
            format!("Output parent is not a directory: '{output_path}'")
        }
        Ok(_) => return None,
        Err(error) => error.to_string(),
    };
    Some(ContractViolation {
        node_id: node_id.to_string(),
        transformation: EXPORT_TRANSFORM.to_string(),
        parameter: EXPORT_OUTPUT_PATH_PARAMETER.to_string(),
        message,
    })
}

/// Sink limits `Export` reads and requires to be positive.
const EXPORT_LIMIT_PARAMETERS: [&str; 4] = [
    "max_rows",
    "max_columns",
    "max_schema_fields",
    "max_estimated_bytes",
];

/// Check that an `Export` sink limit is a positive integer.
///
/// The contract described each limit as a positive integer but only checked presence, so
/// `max_rows = "0"` passed validate and then failed the run with a limit of zero.
fn export_limit_violations(
    node_id: &str,
    params: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Vec<seaglass_config_nickel::contract_validation::ContractViolation> {
    use seaglass_config_nickel::contract_validation::ContractViolation;
    debug_assert_ne!(node_id, "");
    debug_assert_ne!(EXPORT_LIMIT_PARAMETERS.len(), 0);

    let Some(params) = params else {
        return Vec::new();
    };
    let mut violations = Vec::new();
    for parameter in EXPORT_LIMIT_PARAMETERS {
        let Some(value) = params.get(parameter) else {
            continue;
        };
        let text = match value {
            serde_json::Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        if text.parse::<usize>().is_ok_and(|limit| limit > 0) {
            continue;
        }
        violations.push(ContractViolation {
            node_id: node_id.to_string(),
            transformation: EXPORT_TRANSFORM.to_string(),
            parameter: parameter.to_string(),
            message: "must be a positive integer".to_string(),
        });
    }
    violations
}

/// Report a required string parameter that is present but blank.
///
/// `supplied` only ruled out a missing or null value, so `new_name: ""` passed
/// validation and failed during execution (`RenameColumn requires a non-empty
/// 'new_name'`, `RemoveColumn requires at least one column`, ...).
fn blank_required_string_violations(
    node_id: &str,
    type_name: &str,
    params: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Vec<seaglass_config_nickel::contract_validation::ContractViolation> {
    use seaglass_config_nickel::contract_validation::ContractViolation;
    debug_assert_ne!(node_id, "");
    debug_assert_ne!(type_name, "");

    let required = match type_name {
        "RenameColumn" => Some("new_name"),
        "RemoveColumn" => Some("columns"),
        "ReorderColumns" => Some("column_order"),
        _ => None,
    };
    let Some(parameter) = required else {
        return Vec::new();
    };
    let Some(text) = params
        .and_then(|params| params.get(parameter))
        .and_then(serde_json::Value::as_str)
    else {
        return Vec::new();
    };
    if !text.trim().is_empty() {
        return Vec::new();
    }
    vec![ContractViolation {
        node_id: node_id.to_string(),
        transformation: type_name.to_string(),
        parameter: parameter.to_string(),
        message: format!("required parameter '{parameter}' must not be blank"),
    }]
}

/// Report parameters the transformation does not read.
///
/// Registry transforms get this from their parameter contract, but executor-managed
/// transforms have no registry entry, so a typo such as `max_output_rows` (for `max_rows`)
/// silently dropped a sink guardrail.
fn unknown_parameter_violations(
    node_id: &str,
    type_name: &str,
    params: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Vec<seaglass_config_nickel::contract_validation::ContractViolation> {
    use seaglass_config_nickel::contract_validation::ContractViolation;
    debug_assert_ne!(node_id, "");
    debug_assert_ne!(type_name, "");

    let Some(params) = params else {
        return Vec::new();
    };
    let Some(spec) = EXECUTOR_MANAGED_TRANSFORMS
        .iter()
        .find(|spec| spec.name == type_name)
    else {
        return Vec::new();
    };
    let known = |key: &str| {
        spec.parameters.iter().any(|(name, _, _)| *name == key)
            || (type_name == SPLIT_TRANSFORM && key == SPLIT_WHERE_CLAUSE_PARAMETER)
    };
    params
        .keys()
        .filter(|key| !known(key))
        .map(|key| ContractViolation {
            node_id: node_id.to_string(),
            transformation: type_name.to_string(),
            parameter: key.clone(),
            message: format!("unknown parameter '{key}'"),
        })
        .collect()
}

/// Check that an `Export` format is one `build_export_config` accepts.
///
/// An unsupported format passed validation and failed during execution with
/// `Unsupported export format: ...`; the CSV delimiter check only looked at the
/// format when deciding whether a delimiter was required.
fn export_format_violation(
    node_id: &str,
    params: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Option<seaglass_config_nickel::contract_validation::ContractViolation> {
    use seaglass_config_nickel::contract_validation::ContractViolation;
    debug_assert_ne!(node_id, "");
    debug_assert_ne!(EXPORT_FORMAT_PARAMETER, "");

    let value = params?.get(EXPORT_FORMAT_PARAMETER)?;
    let Some(text) = value.as_str() else {
        return Some(ContractViolation {
            node_id: node_id.to_string(),
            transformation: EXPORT_TRANSFORM.to_string(),
            parameter: EXPORT_FORMAT_PARAMETER.to_string(),
            message: "must be a string".to_string(),
        });
    };
    if matches!(
        text.to_ascii_lowercase().as_str(),
        "csv" | "excel" | "xlsx" | "xls" | "json" | "parquet"
    ) {
        return None;
    }
    Some(ContractViolation {
        node_id: node_id.to_string(),
        transformation: EXPORT_TRANSFORM.to_string(),
        parameter: EXPORT_FORMAT_PARAMETER.to_string(),
        message: "must be one of: csv, excel (xlsx/xls), json, parquet".to_string(),
    })
}

/// Check that an `Export` overwrite value parses as a boolean.
///
/// `build_export_config` parses only `true`/`false`; any other value passed
/// validation and failed the run.
fn export_overwrite_violation(
    node_id: &str,
    params: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Option<seaglass_config_nickel::contract_validation::ContractViolation> {
    use seaglass_config_nickel::contract_validation::ContractViolation;
    debug_assert_ne!(node_id, "");
    debug_assert_ne!(EXPORT_OVERWRITE_PARAMETER, "");

    let value = params?.get(EXPORT_OVERWRITE_PARAMETER)?;
    if value.as_bool().is_some() {
        return None;
    }
    let Some(text) = value.as_str() else {
        return Some(ContractViolation {
            node_id: node_id.to_string(),
            transformation: EXPORT_TRANSFORM.to_string(),
            parameter: EXPORT_OVERWRITE_PARAMETER.to_string(),
            message: "must be 'true' or 'false'".to_string(),
        });
    };
    if text.parse::<bool>().is_ok() {
        return None;
    }
    Some(ContractViolation {
        node_id: node_id.to_string(),
        transformation: EXPORT_TRANSFORM.to_string(),
        parameter: EXPORT_OVERWRITE_PARAMETER.to_string(),
        message: "must be 'true' or 'false'".to_string(),
    })
}

/// Check that a CSV `Export` names a delimiter the executor can parse.
///
/// The parameter table cannot express "required when format is csv", and CSV is
/// the default format, so an `Export` with neither `format` nor `csv_delimiter`
/// passes the required-parameter check yet fails at execution. This mirrors
/// `build_export_config` in `seaglass-pipeline`, which parses the delimiter with
/// the same `CsvDelimiter::from_string`.
fn export_delimiter_violation(
    node_id: &str,
    params: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Option<seaglass_config_nickel::contract_validation::ContractViolation> {
    use seaglass_config_nickel::contract_validation::ContractViolation;
    use seaglass_data_io::formats::CsvDelimiter;
    debug_assert_ne!(node_id, "");
    debug_assert_ne!(EXPORT_DELIMITER_PARAMETER, "");

    let param = |name: &str| params.and_then(|params| params.get(name));
    let format = param(EXPORT_FORMAT_PARAMETER)
        .and_then(serde_json::Value::as_str)
        .unwrap_or(EXPORT_DEFAULT_FORMAT);
    if !format.eq_ignore_ascii_case(EXPORT_DEFAULT_FORMAT) {
        return None;
    }
    let message = match param(EXPORT_DELIMITER_PARAMETER).filter(|value| !value.is_null()) {
        None => format!(
            "required parameter '{EXPORT_DELIMITER_PARAMETER}' is missing when format is {EXPORT_DEFAULT_FORMAT} (the default)"
        ),
        Some(value) => {
            let text = match value {
                serde_json::Value::String(text) => text.clone(),
                serde_json::Value::Number(text) => text.to_string(),
                serde_json::Value::Bool(value) => value.to_string(),
                _ => {
                    return Some(ContractViolation {
                        node_id: node_id.to_string(),
                        transformation: EXPORT_TRANSFORM.to_string(),
                        parameter: EXPORT_DELIMITER_PARAMETER.to_string(),
                        message: "must be a string or single-character scalar".to_string(),
                    });
                }
            };
            match CsvDelimiter::from_string(&text) {
                Ok(_) => return None,
                Err(error) => format!("invalid '{EXPORT_DELIMITER_PARAMETER}': {error}"),
            }
        }
    };
    Some(ContractViolation {
        node_id: node_id.to_string(),
        transformation: EXPORT_TRANSFORM.to_string(),
        parameter: EXPORT_DELIMITER_PARAMETER.to_string(),
        message,
    })
}

#[cfg(test)]
mod tests {
    fn violations(pipeline: serde_json::Value) -> Vec<String> {
        super::contract_violations(&pipeline)
            .into_iter()
            .map(|violation| violation.to_string())
            .collect()
    }

    fn pipeline_with(transform: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "pipeline": [{ "id": "n1", "transformations": [transform] }]
        })
    }

    #[test]
    fn missing_required_parameter_is_reported() {
        let found = violations(pipeline_with(serde_json::json!({
            "type": "RenameColumn",
            "column": "name",
            "enabled": true
        })));

        assert_eq!(
            found,
            vec!["[n1] RenameColumn.new_name: required parameter 'new_name' is missing"]
        );
    }

    #[test]
    fn supplied_required_parameter_passes() {
        let found = violations(pipeline_with(serde_json::json!({
            "type": "RenameColumn",
            "column": "name",
            "params": { "new_name": "full_name" }
        })));

        assert_eq!(found.len(), 0, "unexpected violations: {found:?}");
    }

    #[test]
    fn disabled_transform_is_not_checked() {
        let found = violations(pipeline_with(serde_json::json!({
            "type": "Export",
            "column": "*",
            "enabled": false
        })));

        assert_eq!(found.len(), 0, "unexpected violations: {found:?}");
    }

    #[test]
    fn unsupported_export_format_is_reported() {
        let found = violations(pipeline_with(serde_json::json!({
            "type": "Export",
            "column": "*",
            "params": { "output_path": "side.csv", "format": "bogus" }
        })));
        assert_eq!(
            found,
            vec!["[n1] Export.format: must be one of: csv, excel (xlsx/xls), json, parquet"]
        );

        let found = violations(pipeline_with(serde_json::json!({
            "type": "Export",
            "column": "*",
            "params": { "output_path": "side.xlsx", "format": "XLSX" }
        })));
        assert_eq!(found.len(), 0, "unexpected violations: {found:?}");
    }

    #[test]
    fn blank_required_string_parameters_are_reported() {
        for (transform, parameter, value) in [
            ("RenameColumn", "new_name", "  "),
            ("RemoveColumn", "columns", ""),
            ("ReorderColumns", "column_order", "\t"),
        ] {
            let found = violations(pipeline_with(serde_json::json!({
                "type": transform,
                "column": "*",
                "params": { parameter: value }
            })));
            assert_eq!(
                found,
                vec![format!(
                    "[n1] {transform}.{parameter}: required parameter '{parameter}' must not be blank"
                )]
            );
        }
    }

    #[test]
    fn export_delimiter_accepts_a_json_scalar() {
        let found = violations(pipeline_with(serde_json::json!({
            "type": "Export",
            "column": "*",
            "params": {
                "output_path": "side.csv",
                "csv_delimiter": 1
            }
        })));
        assert_eq!(found.len(), 0, "unexpected violations: {found:?}");
    }

    #[test]
    fn export_overwrite_accepts_json_booleans() {
        let found = violations(pipeline_with(serde_json::json!({
            "type": "Export",
            "column": "*",
            "params": {
                "output_path": "side.json",
                "format": "json",
                "overwrite": true
            }
        })));
        assert_eq!(found.len(), 0, "unexpected violations: {found:?}");
    }

    #[test]
    fn conditional_split_labels_are_known_parameters() {
        let found = violations(pipeline_with(serde_json::json!({
            "type": "ConditionalSplit",
            "column": "*",
            "params": {
                "condition": "age >= 18",
                "label_matched": "adults",
                "label_unmatched": "minors"
            }
        })));
        assert_eq!(found.len(), 0, "unexpected violations: {found:?}");
    }

    #[test]
    fn invalid_export_overwrite_is_reported() {
        let found = violations(pipeline_with(serde_json::json!({
            "type": "Export",
            "column": "*",
            "params": {
                "output_path": "side.json",
                "format": "json",
                "overwrite": "yes"
            }
        })));
        assert_eq!(
            found,
            vec!["[n1] Export.overwrite: must be 'true' or 'false'"]
        );
    }

    #[test]
    fn unknown_executor_managed_parameters_are_reported() {
        // `max_output_rows` is a plausible typo for `max_rows`; the executor ignored it,
        // so the sink guardrail silently did nothing.
        let typo = violations(pipeline_with(serde_json::json!({
            "type": "Export",
            "column": "*",
            "params": {
                "output_path": "side.csv",
                "csv_delimiter": "comma",
                "max_output_rows": "5"
            }
        })));
        assert_eq!(
            typo,
            vec!["[n1] Export.max_output_rows: unknown parameter 'max_output_rows'"]
        );

        // Every parameter the executor reads is accepted, including the sink limits.
        let documented = violations(pipeline_with(serde_json::json!({
            "type": "Export",
            "column": "*",
            "params": {
                "output_path": "side.csv",
                "format": "csv",
                "csv_delimiter": "comma",
                "overwrite": "true",
                "max_rows": "5",
                "max_columns": "3",
                "max_schema_fields": "3",
                "max_estimated_bytes": "1024"
            }
        })));
        assert_eq!(documented.len(), 0, "unexpected violations: {documented:?}");

        let zero_limit = violations(pipeline_with(serde_json::json!({
            "type": "Export",
            "column": "*",
            "params": {
                "output_path": "side.csv",
                "format": "csv",
                "csv_delimiter": "comma",
                "max_rows": "0"
            }
        })));
        assert_eq!(
            zero_limit,
            vec!["[n1] Export.max_rows: must be a positive integer"]
        );

        let bad_limit = violations(pipeline_with(serde_json::json!({
            "type": "Export",
            "column": "*",
            "params": {
                "output_path": "side.csv",
                "format": "csv",
                "csv_delimiter": "comma",
                "max_estimated_bytes": "many"
            }
        })));
        assert_eq!(
            bad_limit,
            vec!["[n1] Export.max_estimated_bytes: must be a positive integer"]
        );

        // `ConditionalSplit` reads `params.where_clause` as an alias for `condition`.
        let split = violations(pipeline_with(serde_json::json!({
            "type": "ConditionalSplit",
            "column": "*",
            "params": { "where_clause": "amount > 0" }
        })));
        assert_eq!(split.len(), 0, "unexpected violations: {split:?}");

        let rename = violations(pipeline_with(serde_json::json!({
            "type": "RenameColumn",
            "column": "name",
            "params": { "new_name": "full_name", "typo": "1" }
        })));
        assert_eq!(
            rename,
            vec!["[n1] RenameColumn.typo: unknown parameter 'typo'"]
        );
    }

    #[test]
    fn conditional_split_condition_comes_from_its_params() {
        // The check accepted a top-level `where_clause`, which the executor ignores (the run
        // then failed), and refused `params.where_clause`, which `T.conditional_split`
        // writes and the executor reads.
        let split = |transformation: serde_json::Value| violations(pipeline_with(transformation));

        let helper_shape = split(serde_json::json!({
            "type": "ConditionalSplit", "column": "*", "params": { "where_clause": "amount > 0" }
        }));
        let condition = split(serde_json::json!({
            "type": "ConditionalSplit", "column": "*", "params": { "condition": "amount > 0" }
        }));
        let top_level = split(serde_json::json!({
            "type": "ConditionalSplit", "column": "*", "where_clause": "amount > 0"
        }));

        assert_eq!(
            helper_shape.len(),
            0,
            "unexpected violations: {helper_shape:?}"
        );
        assert_eq!(condition.len(), 0, "unexpected violations: {condition:?}");
        assert_eq!(
            top_level,
            ["[n1] ConditionalSplit.condition: required parameter 'condition' is missing"]
        );
    }

    fn export_with(params: serde_json::Value) -> serde_json::Value {
        pipeline_with(serde_json::json!({
            "type": "Export",
            "column": "*",
            "params": params
        }))
    }

    #[test]
    fn csv_export_without_delimiter_is_reported() {
        // CSV is Export's default format, so omitting `format` still needs a delimiter.
        let found = violations(export_with(
            serde_json::json!({ "output_path": "side.csv" }),
        ));

        assert_eq!(
            found,
            vec![
                "[n1] Export.csv_delimiter: required parameter 'csv_delimiter' is missing when format is csv (the default)"
            ]
        );
    }

    #[test]
    fn explicit_csv_format_is_matched_case_insensitively() {
        let found = violations(export_with(serde_json::json!({
            "output_path": "side.csv",
            "format": "CSV"
        })));

        assert_eq!(found.len(), 1, "unexpected violations: {found:?}");
    }

    #[test]
    fn export_output_paths_are_checked_before_execution() {
        // The policy checks ran only when the Export executed, so `validate` said OK and the run
        // failed with exit 4 for a path it refuses statically.
        let path = |output_path: &str| {
            violations(export_with(serde_json::json!({
                "output_path": output_path,
                "format": "parquet"
            })))
        };

        let traversal = path("../escape.parquet");
        let absolute = path("/tmp/escape.parquet");
        let empty = path("");
        let relative = path("nested/side.parquet");

        assert_eq!(traversal.len(), 1, "{traversal:?}");
        assert!(
            traversal[0].contains("output path traversal is not allowed"),
            "{traversal:?}"
        );
        assert_eq!(absolute.len(), 1, "{absolute:?}");
        assert!(
            absolute[0].contains("absolute output paths require"),
            "{absolute:?}"
        );
        assert_eq!(empty.len(), 1, "{empty:?}");
        assert!(empty[0].contains("must not be empty"), "{empty:?}");
        assert_eq!(relative.len(), 0, "unexpected violations: {relative:?}");
    }

    #[test]
    fn non_csv_export_needs_no_delimiter() {
        for format in ["parquet", "json", "excel"] {
            let found = violations(export_with(serde_json::json!({
                "output_path": "side.out",
                "format": format
            })));

            assert_eq!(found.len(), 0, "{format}: unexpected violations: {found:?}");
        }
    }

    #[test]
    fn delimiters_the_executor_accepts_pass() {
        // Names are case-insensitive; any other single-byte character is literal.
        for delimiter in [
            "comma",
            "Semicolon",
            "TAB",
            "pipe",
            ",",
            ";",
            "\t",
            "\\t",
            "|",
            "@",
            "X",
        ] {
            let found = violations(export_with(serde_json::json!({
                "output_path": "side.csv",
                "csv_delimiter": delimiter
            })));

            assert_eq!(
                found.len(),
                0,
                "{delimiter:?}: unexpected violations: {found:?}"
            );
        }
    }

    #[test]
    fn delimiters_the_executor_rejects_are_reported() {
        for delimiter in ["semi", "||", "", "\"", "'", "§"] {
            let found = violations(export_with(serde_json::json!({
                "output_path": "side.csv",
                "csv_delimiter": delimiter
            })));

            assert!(
                matches!(found.as_slice(), [only] if only.contains("invalid 'csv_delimiter'")),
                "{delimiter:?}: unexpected violations: {found:?}"
            );
        }
    }
}
