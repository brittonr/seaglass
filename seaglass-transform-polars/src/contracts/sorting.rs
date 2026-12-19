#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "fallible parsing preserves structured rejection behavior; assertions would turn invalid input into panics"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "sort column inputs are a closed untagged wire domain and malformed additions must remain explicit schema changes"
    )
)]
fn parse_sort_columns(
    value: &str,
    default_descending: bool,
) -> Result<Vec<SortColumnSpec>, DataParamContractError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(invalid(
            PARAM_COLUMNS,
            "must specify at least one column".to_string(),
        ));
    }

    let columns = if trimmed.starts_with('[') {
        parse_sort_entries(trimmed, default_descending)?
    } else {
        parse_column_list(trimmed, PARAM_COLUMNS)?
            .into_iter()
            .map(|column| SortColumnSpec {
                column,
                descending: default_descending,
            })
            .collect::<Vec<_>>()
    };

    validate_sort_columns(&columns)?;
    Ok(columns)
}

/// Parse a JSON array of sort entries, keeping the mixed column-name/object
/// form while reporting a precise reason when the array is malformed.
fn parse_sort_entries(
    value: &str,
    default_descending: bool,
) -> Result<Vec<SortColumnSpec>, DataParamContractError> {
    if let Ok(specs) = serde_json::from_str::<Vec<SortColumnSpec>>(value) {
        return Ok(specs);
    }
    if let Ok(names) = serde_json::from_str::<Vec<String>>(value) {
        return Ok(names
            .into_iter()
            .map(|column| SortColumnSpec {
                column,
                descending: default_descending,
            })
            .collect());
    }
    let entries: Vec<SortColumnInput> = serde_json::from_str(value).map_err(|_| {
        invalid(
            PARAM_COLUMNS,
            "must be a JSON array of column names or {\"column\", \"descending\"} objects"
                .to_string(),
        )
    })?;
    Ok(entries
        .into_iter()
        .map(|entry| match entry {
            SortColumnInput::Spec(spec) => spec,
            SortColumnInput::Column(column) => SortColumnSpec {
                column,
                descending: default_descending,
            },
        })
        .collect())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
    )
)]
fn parse_bool_list(value: &str, parameter: &str) -> Result<Vec<bool>, DataParamContractError> {
    let trimmed = value.trim();
    if trimmed.starts_with('[') {
        return serde_json::from_str::<Vec<bool>>(trimmed)
            .map_err(|error| invalid(parameter, format!("{JSON_ARRAY_REASON}: {error}")));
    }

    trimmed
        .split(',')
        .map(|part| parse_bool_text(parameter, part.trim()))
        .collect()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn parse_optional_bool(
    params: &std::collections::HashMap<String, String>,
    parameter: &str,
    default: bool,
) -> Result<bool, DataParamContractError> {
    match params.get(parameter) {
        Some(value) => parse_bool_text(parameter, value),
        None => Ok(default),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn parse_bool_text(parameter: &str, value: &str) -> Result<bool, DataParamContractError> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(invalid(parameter, BOOLEAN_REASON.to_string())),
    }
}

fn parse_keep(value: &str) -> Result<DeduplicateKeep, DataParamContractError> {
    match value {
        "first" => Ok(DeduplicateKeep::First),
        "last" => Ok(DeduplicateKeep::Last),
        "none" => Ok(DeduplicateKeep::None),
        unknown => Err(invalid(
            PARAM_KEEP,
            format!("unknown keep strategy '{unknown}', expected 'first', 'last', or 'none'"),
        )),
    }
}

fn validate_sort_columns(columns: &[SortColumnSpec]) -> Result<(), DataParamContractError> {
    if columns.is_empty() {
        return Err(invalid(
            PARAM_COLUMNS,
            "must specify at least one column".to_string(),
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for spec in columns {
        let column = spec.column.trim();
        if column.is_empty() {
            return Err(invalid(
                PARAM_COLUMNS,
                "column names must not be empty".to_string(),
            ));
        }
        if column == "*" {
            return Err(invalid(
                PARAM_COLUMNS,
                "\'*\' is the whole-row placeholder for a transformation\'s column field, not a list entry; name the columns".to_string(),
            ));
        }
        if !seen.insert(column) {
            return Err(invalid(
                PARAM_COLUMNS,
                format!("sort column '{column}' is listed more than once; name it once"),
            ));
        }
    }
    Ok(())
}

fn validate_columns(parameter: &str, columns: &[String]) -> Result<(), DataParamContractError> {
    for column in columns {
        let column = column.trim();
        if column.is_empty() {
            return Err(invalid(
                parameter,
                "column names must not be empty".to_string(),
            ));
        }
        // Polars reads a `*` entry as a wildcard (`Sort` sorted by every column), while
        // `Deduplicate` and the join keys failed with `column '*' not found`; the docs say
        // list entries are literal column names.
        if column == "*" {
            return Err(invalid(
                parameter,
                "\'*\' is the whole-row placeholder for a transformation\'s column field, not a list entry; name the columns".to_string(),
            ));
        }
    }
    Ok(())
}
