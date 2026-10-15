//! Pure aggregation configuration logic.
//!
//! Functional core: business logic for aggregation configuration management.
//! No I/O, no side effects, no framework dependencies.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AggregationConfig {
    pub column: String,
    pub function: String,
    pub alias: String,
}

pub struct AggregationAliasInput<'a> {
    pub column: &'a str,
    pub function: &'a str,
}

/// Compute auto-alias for an aggregation based on column and function.
/// Pure function: no I/O, no side effects.
pub fn compute_auto_alias(input: AggregationAliasInput<'_>) -> String {
    if input.column == "*" {
        input.function.to_string()
    } else {
        format!("{}_{}", input.column, input.function)
    }
}

/// Add a new aggregation to the list.
/// Pure function: returns new Vec, does not mutate.
pub fn add_aggregation(
    aggregations: &[AggregationConfig],
    default_column: &str,
) -> Vec<AggregationConfig> {
    let mut result = aggregations.to_vec();
    result.push(AggregationConfig {
        column: default_column.to_string(),
        function: "sum".to_string(),
        alias: compute_auto_alias(AggregationAliasInput {
            column: default_column,
            function: "sum",
        }),
    });
    result
}

/// Update the column of an aggregation at the given index, auto-updating the alias.
/// Pure function: returns new Vec if index is valid, None otherwise.
pub fn update_aggregation_column(
    aggregations: &[AggregationConfig],
    index: u64,
    new_column: &str,
) -> Option<Vec<AggregationConfig>> {
    let index = usize::try_from(index).ok()?;
    if index >= aggregations.len() {
        return None;
    }
    let mut result = aggregations.to_vec();
    result[index].column = new_column.to_string();
    result[index].alias = compute_auto_alias(AggregationAliasInput {
        column: new_column,
        function: &result[index].function,
    });
    Some(result)
}

/// Update the function of an aggregation at the given index, auto-updating the alias.
/// Pure function: returns new Vec if index is valid, None otherwise.
pub fn update_aggregation_function(
    aggregations: &[AggregationConfig],
    index: u64,
    new_function: &str,
) -> Option<Vec<AggregationConfig>> {
    let index = usize::try_from(index).ok()?;
    if index >= aggregations.len() {
        return None;
    }
    let mut result = aggregations.to_vec();
    result[index].function = new_function.to_string();
    result[index].alias = compute_auto_alias(AggregationAliasInput {
        column: &result[index].column,
        function: new_function,
    });
    Some(result)
}

/// Update the alias of an aggregation at the given index.
/// Pure function: returns new Vec if index is valid, None otherwise.
pub fn update_aggregation_alias(
    aggregations: &[AggregationConfig],
    index: u64,
    new_alias: &str,
) -> Option<Vec<AggregationConfig>> {
    let index = usize::try_from(index).ok()?;
    if index >= aggregations.len() {
        return None;
    }
    let mut result = aggregations.to_vec();
    result[index].alias = new_alias.to_string();
    Some(result)
}

/// Remove an aggregation at the given index.
/// Pure function: returns new Vec if index is valid, None otherwise.
pub fn remove_aggregation(
    aggregations: &[AggregationConfig],
    index: u64,
) -> Option<Vec<AggregationConfig>> {
    let index = usize::try_from(index).ok()?;
    if index >= aggregations.len() {
        return None;
    }
    let mut result = aggregations.to_vec();
    result.remove(index);
    Some(result)
}

/// Serialize aggregations to compact JSON string.
/// Pure function: no I/O.
pub fn serialize_aggregations(aggregations: &[AggregationConfig]) -> Result<String, String> {
    serde_json::to_string(aggregations).map_err(|e| e.to_string())
}

/// Serialize aggregations to pretty-printed JSON for display.
/// Pure function: no I/O.
pub fn format_aggregation_json(aggregations: &[AggregationConfig]) -> String {
    serde_json::to_string_pretty(aggregations).unwrap_or_default()
}

/// Parse aggregations from JSON string.
/// Pure function: no I/O.
pub fn parse_aggregations(json: &str) -> Vec<AggregationConfig> {
    if json.is_empty() {
        return vec![AggregationConfig {
            column: "*".to_string(),
            function: "count".to_string(),
            alias: "count".to_string(),
        }];
    }
    serde_json::from_str::<Vec<AggregationConfig>>(json).unwrap_or_else(|_| {
        vec![AggregationConfig {
            column: "*".to_string(),
            function: "count".to_string(),
            alias: "count".to_string(),
        }]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_alias_regular_column() {
        assert_eq!(
            compute_auto_alias(AggregationAliasInput {
                column: "price",
                function: "sum",
            }),
            "price_sum"
        );
    }

    #[test]
    fn auto_alias_star() {
        assert_eq!(
            compute_auto_alias(AggregationAliasInput {
                column: "*",
                function: "count",
            }),
            "count"
        );
    }

    #[test]
    fn add_aggregation_appends() {
        let aggs = vec![];
        let result = add_aggregation(&aggs, "revenue");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].column, "revenue");
        assert_eq!(result[0].function, "sum");
        assert_eq!(result[0].alias, "revenue_sum");
    }

    #[test]
    fn update_column_auto_updates_alias() {
        let aggs = vec![AggregationConfig {
            column: "old".to_string(),
            function: "avg".to_string(),
            alias: "old_avg".to_string(),
        }];
        let result = update_aggregation_column(&aggs, 0, "new").unwrap();
        assert_eq!(result[0].column, "new");
        assert_eq!(result[0].alias, "new_avg");
    }

    #[test]
    fn update_column_invalid_index() {
        let aggs = vec![];
        assert!(update_aggregation_column(&aggs, 0, "x").is_none());
    }

    #[test]
    fn update_function_auto_updates_alias() {
        let aggs = vec![AggregationConfig {
            column: "price".to_string(),
            function: "sum".to_string(),
            alias: "price_sum".to_string(),
        }];
        let result = update_aggregation_function(&aggs, 0, "max").unwrap();
        assert_eq!(result[0].function, "max");
        assert_eq!(result[0].alias, "price_max");
    }

    #[test]
    fn update_alias_manual() {
        let aggs = vec![AggregationConfig {
            column: "x".to_string(),
            function: "sum".to_string(),
            alias: "x_sum".to_string(),
        }];
        let result = update_aggregation_alias(&aggs, 0, "total").unwrap();
        assert_eq!(result[0].alias, "total");
    }

    #[test]
    fn remove_aggregation_valid() {
        let aggs = vec![
            AggregationConfig {
                column: "a".to_string(),
                function: "sum".to_string(),
                alias: "a_sum".to_string(),
            },
            AggregationConfig {
                column: "b".to_string(),
                function: "avg".to_string(),
                alias: "b_avg".to_string(),
            },
        ];
        let result = remove_aggregation(&aggs, 0).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].column, "b");
    }

    #[test]
    fn remove_aggregation_invalid_index() {
        let aggs = vec![];
        assert!(remove_aggregation(&aggs, 0).is_none());
    }

    #[test]
    fn serialize_roundtrip() {
        let aggs = vec![AggregationConfig {
            column: "x".to_string(),
            function: "sum".to_string(),
            alias: "total".to_string(),
        }];
        let json = serialize_aggregations(&aggs).unwrap();
        let parsed = parse_aggregations(&json);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].column, "x");
        assert_eq!(parsed[0].alias, "total");
    }

    #[test]
    fn parse_empty_returns_default() {
        let parsed = parse_aggregations("");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].column, "*");
        assert_eq!(parsed[0].function, "count");
    }

    #[test]
    fn parse_invalid_json_returns_default() {
        let parsed = parse_aggregations("not json");
        assert_eq!(parsed[0].function, "count");
    }

    #[test]
    fn format_aggregation_json_pretty() {
        let aggs = vec![AggregationConfig {
            column: "x".to_string(),
            function: "sum".to_string(),
            alias: "total".to_string(),
        }];
        let pretty = format_aggregation_json(&aggs);
        assert!(pretty.contains('\n'));
        assert!(pretty.contains("\"column\""));
    }
}
