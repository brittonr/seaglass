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
        let entries: Vec<SortColumnInput> = serde_json::from_str(trimmed)
            .map_err(|error| invalid(PARAM_COLUMNS, format!("{JSON_ARRAY_REASON}: {error}")))?;
        entries
            .into_iter()
            .map(|entry| match entry {
                SortColumnInput::Spec(spec) => spec,
                SortColumnInput::Column(column) => SortColumnSpec {
                    column,
                    descending: default_descending,
                },
            })
            .collect::<Vec<_>>()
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
    for spec in columns {
        if spec.column.trim().is_empty() {
            return Err(invalid(
                PARAM_COLUMNS,
                "column names must not be empty".to_string(),
            ));
        }
    }
    Ok(())
}

fn validate_columns(parameter: &str, columns: &[String]) -> Result<(), DataParamContractError> {
    for column in columns {
        if column.trim().is_empty() {
            return Err(invalid(
                parameter,
                "column names must not be empty".to_string(),
            ));
        }
    }
    Ok(())
}
