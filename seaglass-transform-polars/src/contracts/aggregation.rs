#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "fallible parsing preserves structured rejection behavior; assertions would turn invalid input into panics"
    )
)]
fn parse_aggregations(value: &str) -> Result<Vec<AggregationSpec>, DataParamContractError> {
    let parsed: serde_json::Value = serde_json::from_str(value).map_err(|error| {
        invalid(
            PARAM_AGGREGATIONS,
            format!("{JSON_OBJECT_OR_ARRAY_REASON}: {error}"),
        )
    })?;

    let aggregations = match parsed {
        serde_json::Value::Array(values) => parse_aggregation_array(values)?,
        serde_json::Value::Object(map) => parse_legacy_aggregation_map(map)?,
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => {
            return Err(invalid(
                PARAM_AGGREGATIONS,
                JSON_OBJECT_OR_ARRAY_REASON.to_string(),
            ));
        }
    };

    if aggregations.is_empty() {
        return Err(invalid(
            PARAM_AGGREGATIONS,
            "must specify at least one aggregation".to_string(),
        ));
    }
    validate_aggregations(&aggregations)?;
    Ok(aggregations)
}

fn parse_aggregation_array(
    values: Vec<serde_json::Value>,
) -> Result<Vec<AggregationSpec>, DataParamContractError> {
    let value = serde_json::Value::Array(values);
    serde_json::from_value::<Vec<AggregationSpec>>(value).map_err(|error| {
        invalid(
            PARAM_AGGREGATIONS,
            format!("must be an array of objects with column, function, and alias: {error}"),
        )
    })
}

fn parse_legacy_aggregation_map(
    map: serde_json::Map<String, serde_json::Value>,
) -> Result<Vec<AggregationSpec>, DataParamContractError> {
    let mut aggregations = Vec::with_capacity(map.len());
    for (column, function_value) in map {
        let Some(function) = function_value.as_str() else {
            return Err(invalid(
                PARAM_AGGREGATIONS,
                format!("legacy aggregation for column '{column}' must be a function string"),
            ));
        };
        aggregations.push(AggregationSpec {
            alias: default_aggregation_alias(&column, function),
            column,
            function: function.to_string(),
        });
    }
    Ok(aggregations)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
    )
)]
fn default_aggregation_alias(column: &str, function: &str) -> String {
    if column == "*" {
        return function.to_string();
    }
    format!("{column}_{function}")
}

fn validate_aggregations(aggregations: &[AggregationSpec]) -> Result<(), DataParamContractError> {
    for aggregation in aggregations {
        validate_aggregation_field(PARAM_AGGREGATIONS, "column", &aggregation.column)?;
        validate_aggregation_field(PARAM_AGGREGATIONS, "function", &aggregation.function)?;
        validate_aggregation_field(PARAM_AGGREGATIONS, "alias", &aggregation.alias)?;
        // A `*` aggregation column is the count-all-rows form; a `*` alias would publish a
        // column the placeholder rules make unusable downstream.
        if aggregation.alias.trim() == "*" {
            return Err(invalid(
                PARAM_AGGREGATIONS,
                "aggregation alias '*' is the whole-row placeholder, not an output column name"
                    .to_string(),
            ));
        }
        if !VALID_AGGREGATION_FUNCTIONS.contains(&aggregation.function.as_str()) {
            return Err(invalid(
                PARAM_AGGREGATIONS,
                format!(
                    "function '{}' is not supported; valid functions: {}",
                    aggregation.function,
                    VALID_AGGREGATION_FUNCTIONS.join(", ")
                ),
            ));
        }
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
    )
)]
fn validate_aggregation_field(
    parameter: &str,
    field: &str,
    value: &str,
) -> Result<(), DataParamContractError> {
    if value.trim().is_empty() {
        return Err(invalid(
            parameter,
            format!("aggregation {field} must not be empty"),
        ));
    }
    Ok(())
}
