pub fn parse_key_value_params(
    raw: &str,
) -> Result<std::collections::HashMap<String, String>, DataParamContractError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(std::collections::HashMap::new());
    }

    let assignments = split_top_level_assignments(trimmed)?;
    let mut params = std::collections::HashMap::with_capacity(assignments.len());
    for assignment in assignments {
        insert_assignment(&mut params, &assignment)?;
    }
    Ok(params)
}

/// Parse Sort parameters from canonical and legacy shapes.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::nondeterministic_output,
        reason = "sort parsing reads only named keys and constructs every output sequence in explicit order"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "fallible parsing preserves structured rejection behavior; assertions would turn invalid input into panics"
    )
)]
pub fn parse_sort_params(
    params: &std::collections::HashMap<String, String>,
    fallback_column: &str,
) -> Result<SortParams, DataParamContractError> {
    let is_nulls_last = parse_optional_bool(params, PARAM_NULLS_LAST, DEFAULT_NULLS_LAST)?;

    if let Some(columns_text) = params.get(PARAM_COLUMNS) {
        let is_ascending = parse_optional_bool(params, PARAM_ASCENDING, DEFAULT_ASCENDING)?;
        let columns = parse_sort_columns(columns_text, !is_ascending)?;
        return Ok(SortParams {
            columns,
            nulls_last: is_nulls_last,
        });
    }

    if let Some(by_text) = params.get(PARAM_BY) {
        let columns = parse_column_list(by_text, PARAM_BY)?;
        let descending_text = params
            .get(PARAM_DESCENDING)
            .ok_or_else(|| missing(PARAM_DESCENDING))?;
        let descending = parse_bool_list(descending_text, PARAM_DESCENDING)?;
        if columns.len() != descending.len() {
            return Err(invalid(
                PARAM_DESCENDING,
                "must have the same length as by".to_string(),
            ));
        }
        let specs = columns
            .into_iter()
            .zip(descending)
            .map(|(column, descending)| SortColumnSpec { column, descending })
            .collect::<Vec<_>>();
        validate_sort_columns(&specs)?;
        return Ok(SortParams {
            columns: specs,
            nulls_last: is_nulls_last,
        });
    }

    let column = params
        .get(PARAM_COLUMN)
        .map(String::as_str)
        .filter(|column| !column.trim().is_empty())
        .unwrap_or(fallback_column)
        .trim()
        .to_string();
    if column.is_empty() {
        return Err(missing(PARAM_COLUMN));
    }

    let is_ascending = parse_optional_bool(params, PARAM_ASCENDING, DEFAULT_ASCENDING)?;
    Ok(SortParams {
        columns: vec![SortColumnSpec {
            column,
            descending: !is_ascending,
        }],
        nulls_last: is_nulls_last,
    })
}

/// Parse Deduplicate parameters from canonical and legacy shapes.
pub fn parse_deduplicate_params(
    params: &std::collections::HashMap<String, String>,
) -> Result<DeduplicateParams, DataParamContractError> {
    let columns = match params.get(PARAM_COLUMNS) {
        Some(columns_text) => parse_column_list(columns_text, PARAM_COLUMNS)?,
        None => match params.get(PARAM_SUBSET) {
            Some(columns_text) => parse_column_list(columns_text, PARAM_SUBSET)?,
            None => Vec::new(),
        },
    };
    let keep = match params.get(PARAM_KEEP) {
        Some(keep) => parse_keep(keep)?,
        None => DEFAULT_KEEP,
    };
    Ok(DeduplicateParams { columns, keep })
}

/// Parse Aggregate parameters from canonical and legacy shapes.
pub fn parse_aggregate_params(
    params: &std::collections::HashMap<String, String>,
) -> Result<AggregateParams, DataParamContractError> {
    let group_by = match params.get(PARAM_GROUP_BY) {
        Some(group_by_text) => parse_column_list(group_by_text, PARAM_GROUP_BY)?,
        None => Vec::new(),
    };
    let aggregations_text = params
        .get(PARAM_AGGREGATIONS)
        .ok_or_else(|| missing(PARAM_AGGREGATIONS))?;
    let aggregations = parse_aggregations(aggregations_text)?;
    Ok(AggregateParams {
        group_by,
        aggregations,
    })
}

/// Parse GroupBy parameters from canonical and legacy shapes.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "fallible parsing preserves structured rejection behavior; assertions would turn invalid input into panics"
    )
)]
pub fn parse_group_by_params(
    params: &std::collections::HashMap<String, String>,
) -> Result<GroupByParams, DataParamContractError> {
    let columns_text = params
        .get(PARAM_COLUMNS)
        .ok_or_else(|| missing(PARAM_COLUMNS))?;
    let columns = parse_column_list(columns_text, PARAM_COLUMNS)?;
    if columns.is_empty() {
        return Err(invalid(
            PARAM_COLUMNS,
            "must specify at least one column".to_string(),
        ));
    }

    let aggregations_text = params
        .get(PARAM_AGGREGATIONS)
        .ok_or_else(|| missing(PARAM_AGGREGATIONS))?;
    let aggregations = parse_aggregations(aggregations_text)?;
    Ok(GroupByParams {
        columns,
        aggregations,
    })
}

/// Serialize normalized sort columns for durable transformation params.
pub fn canonical_sort_columns_json(
    columns: &[SortColumnSpec],
) -> Result<String, DataParamContractError> {
    serde_json::to_string(columns).map_err(|error| invalid(PARAM_COLUMNS, error.to_string()))
}

/// Serialize normalized aggregation specs for durable transformation params.
pub fn canonical_aggregations_json(
    aggregations: &[AggregationSpec],
) -> Result<String, DataParamContractError> {
    serde_json::to_string(aggregations)
        .map_err(|error| invalid(PARAM_AGGREGATIONS, error.to_string()))
}

/// Serialize a normalized column list for durable transformation params.
pub fn canonical_string_array_json(
    parameter: &str,
    columns: &[String],
) -> Result<String, DataParamContractError> {
    serde_json::to_string(columns).map_err(|error| invalid(parameter, error.to_string()))
}

/// Parse a column-list value from JSON-array or comma-separated legacy text.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
    )
)]
pub fn parse_column_list(
    value: &str,
    parameter: &str,
) -> Result<Vec<String>, DataParamContractError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let columns = if trimmed.starts_with('[') {
        serde_json::from_str::<Vec<String>>(trimmed)
            .map_err(|error| invalid(parameter, format!("{JSON_ARRAY_REASON}: {error}")))?
    } else {
        trimmed
            .split(',')
            .map(|part| part.trim().to_string())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
    };

    validate_columns(parameter, &columns)?;
    Ok(columns)
}
