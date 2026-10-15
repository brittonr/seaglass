fn validate_columns_exist(
    df: &DataFrame,
    columns: &[String],
    side: &str,
) -> Result<(), seaglass_types::errors::SchemaError> {
    debug_assert!(!side.trim().is_empty());
    debug_assert!(columns.iter().all(|column| !column.trim().is_empty()));
    let schema_names: Vec<&str> = df
        .get_column_names()
        .into_iter()
        .map(|s| s.as_str())
        .collect();
    for col_name in columns {
        if !schema_names.contains(&col_name.as_str()) {
            return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
                parameter: format!("{side}_on"),
                value: col_name.clone(),
                reason: format!(
                    "Column '{}' not found in {} input. Available: {}",
                    col_name,
                    side,
                    schema_names.join(", ")
                ),
            });
        }
    }
    Ok(())
}

struct ColumnListParse<'a> {
    json: &'a str,
    parameter: &'static str,
}

/// Parse a JSON array string into a Vec<String>.
fn parse_column_list(
    request: ColumnListParse<'_>,
) -> Result<Vec<String>, seaglass_types::errors::SchemaError> {
    assert!(request.json.len() <= MAX_COLUMN_LIST_JSON_BYTES);

    serde_json::from_str::<Vec<String>>(request.json).map_err(|e| {
        seaglass_types::errors::SchemaError::InvalidParameterValue {
            parameter: request.parameter.to_string(),
            value: request.json.to_string(),
            reason: format!("Expected JSON array of column names: {e}"),
        }
    })
}

/// Extract join parameters from TransformationArgs.
pub fn extract_join_params(
    params: &HashMap<String, String>,
) -> Result<(JoinKind, Vec<String>, Vec<String>, String), seaglass_types::errors::SchemaError> {
    debug_assert!(params.len() <= params.capacity());
    debug_assert!(params.keys().all(|key| !key.trim().is_empty()));
    let join_type_str = params
        .get("join_type")
        .map(|s| s.as_str())
        .unwrap_or("inner");
    let join_kind = JoinKind::from_str_param(join_type_str)?;

    let suffix = params
        .get("suffix")
        .cloned()
        .unwrap_or_else(|| "_right".to_string());

    if join_kind == JoinKind::Cross {
        return Ok((join_kind, vec![], vec![], suffix));
    }

    let left_on_str = params.get("left_on").ok_or_else(|| {
        seaglass_types::errors::SchemaError::MissingParameter {
            transformation: "Join".to_string(),
            parameter: "left_on".to_string(),
        }
    })?;
    let right_on_str = params.get("right_on").ok_or_else(|| {
        seaglass_types::errors::SchemaError::MissingParameter {
            transformation: "Join".to_string(),
            parameter: "right_on".to_string(),
        }
    })?;

    let left_on = parse_column_list(ColumnListParse {
        json: left_on_str,
        parameter: "left_on",
    })?;
    let right_on = parse_column_list(ColumnListParse {
        json: right_on_str,
        parameter: "right_on",
    })?;

    Ok((join_kind, left_on, right_on, suffix))
}

// Join transformation — registry entry for metadata, parameter validation, and marker expression.
