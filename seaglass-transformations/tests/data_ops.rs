#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_transformations::init;
use seaglass_transformations::registry::{
    get_transformation, list_transformations, TransformationArgs,
};
use std::collections::HashMap;
use std::sync::Once;

static INIT: Once = Once::new();

fn ensure_registry() {
    INIT.call_once(|| {
        init::init_builtin_transformations();
    });
}

fn apply(
    name: &str,
    df: DataFrame,
    column: &str,
    params: HashMap<String, String>,
) -> Option<DataFrame> {
    ensure_registry();
    let transformation_result = get_transformation(name);
    assert!(
        transformation_result.is_ok(),
        "registry lookup should succeed for {name}"
    );
    let Ok(transformation_option) = transformation_result else {
        return None;
    };
    assert!(
        transformation_option.is_some(),
        "{name} should be registered"
    );
    let transformation = transformation_option?;

    let args = TransformationArgs {
        column: column.to_string(),
        params,
        where_clause: None,
    };
    let expression_result = transformation.execute(&args);
    assert!(expression_result.is_ok(), "{name} execute should succeed");
    let Ok(expression) = expression_result else {
        return None;
    };
    let collect_result = df.lazy().with_column(expression.alias(column)).collect();
    assert!(collect_result.is_ok(), "{name} collect should succeed");
    collect_result.ok()
}

fn params(entries: &[(&str, &str)]) -> HashMap<String, String> {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn dataframe_or_return(result: PolarsResult<DataFrame>) -> Option<DataFrame> {
    assert!(result.is_ok(), "test fixture should build");
    result.ok()
}

fn column_or_return<'a>(df: &'a DataFrame, column_name: &str) -> Option<&'a Column> {
    let column_result = df.column(column_name);
    assert!(column_result.is_ok(), "column {column_name} should exist");
    column_result.ok()
}

fn transformation_is_registered(name: &str) -> bool {
    ensure_registry();
    let transformation_result = get_transformation(name);
    assert!(
        transformation_result.is_ok(),
        "registry lookup should succeed for {name}"
    );
    let Ok(transformation_option) = transformation_result else {
        return false;
    };
    transformation_option.is_some()
}

#[test]
fn sort_metadata_exists() {
    ensure_registry();
    let transformation_result = get_transformation("Sort");
    assert!(transformation_result.is_ok(), "Sort lookup should succeed");
    let Ok(transformation_option) = transformation_result else {
        return;
    };
    assert!(transformation_option.is_some(), "Sort should be registered");
    let Some(transformation) = transformation_option else {
        return;
    };
    assert_eq!(transformation.metadata().name, "Sort");
}

#[test]
fn filter_metadata_exists() {
    assert!(transformation_is_registered("Filter"));
}

#[test]
fn deduplicate_metadata_exists() {
    assert!(transformation_is_registered("Deduplicate"));
}

#[test]
fn aggregate_metadata_exists() {
    assert!(transformation_is_registered("Aggregate"));
}

#[test]
fn sql_query_metadata_exists() {
    assert!(transformation_is_registered("SqlQuery"));
}

#[test]
fn fill_null_metadata_exists() {
    assert!(transformation_is_registered("FillNull"));
}

#[test]
fn group_by_metadata_exists() {
    assert!(transformation_is_registered("GroupBy"));
}

#[test]
fn sum_metadata_exists() {
    assert!(transformation_is_registered("Sum"));
}

#[test]
fn count_metadata_exists() {
    assert!(transformation_is_registered("Count"));
}

#[test]
fn average_metadata_exists() {
    assert!(transformation_is_registered("Average"));
}

#[test]
fn min_max_metadata_exists() {
    assert!(transformation_is_registered("Min"));
    assert!(transformation_is_registered("Max"));
}

#[test]
fn fill_null_replaces_nulls() {
    let Some(df) = dataframe_or_return(df!("x" => [Some("a"), None, Some("c")])) else {
        return;
    };
    let Some(result) = apply("FillNull", df, "x", params(&[("value", "MISSING")])) else {
        return;
    };
    let Some(column) = column_or_return(&result, "x") else {
        return;
    };
    let string_result = column.str();
    assert!(string_result.is_ok(), "x column should be string");
    let Ok(string_values) = string_result else {
        return;
    };
    let values: Vec<&str> = string_values.iter().flatten().collect();
    assert_eq!(values, vec!["a", "MISSING", "c"]);
}

#[test]
fn all_registered_have_nonempty_name() {
    ensure_registry();
    let all_result = list_transformations();
    assert!(all_result.is_ok(), "listing transformations should succeed");
    let Ok(transformations) = all_result else {
        return;
    };
    assert!(!transformations.is_empty());
    for metadata in &transformations {
        assert!(!metadata.name.is_empty(), "Empty name for transform");
        assert!(
            !metadata.description.is_empty(),
            "Empty description for {}",
            metadata.name
        );
    }
}

#[test]
fn all_registered_have_category() {
    ensure_registry();
    let all_result = list_transformations();
    assert!(all_result.is_ok(), "listing transformations should succeed");
    let Ok(transformations) = all_result else {
        return;
    };
    for metadata in &transformations {
        let category_name = format!("{:?}", metadata.category);
        assert!(
            !category_name.is_empty(),
            "{} should expose a debuggable category",
            metadata.name
        );
    }
}

#[test]
fn registry_count_at_least_20() {
    ensure_registry();
    let all_result = list_transformations();
    assert!(all_result.is_ok(), "listing transformations should succeed");
    let Ok(transformations) = all_result else {
        return;
    };
    assert!(
        transformations.len() >= 20,
        "Expected at least 20 transforms, got {}",
        transformations.len()
    );
}

#[test]
fn all_registered_have_unique_names() {
    ensure_registry();
    let all_result = list_transformations();
    assert!(all_result.is_ok(), "listing transformations should succeed");
    let Ok(transformations) = all_result else {
        return;
    };

    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for metadata in &transformations {
        assert!(
            seen.insert(metadata.name.clone()),
            "Duplicate transformation name: {}",
            metadata.name
        );
    }
    assert_eq!(
        seen.len(),
        transformations.len(),
        "Unique name count should match total count"
    );
}

/// Key no transformation declares; `validate_params` must name it when refusing.
const UNDECLARED_PARAM: &str = "__undeclared";

/// Parameters a definition accepts: its first example, else every declared default.
fn accepted_params(
    metadata: &seaglass_transformations::TransformationMetadata,
) -> HashMap<String, String> {
    if let Some(example) = metadata.examples.first() {
        return example.params.clone();
    }
    metadata
        .parameters
        .iter()
        .filter_map(|parameter| {
            let value = parameter.default_value.clone()?;
            Some((parameter.name.clone(), value))
        })
        .collect()
}

/// The transformation factory and WASM registry call `validate_params` directly,
/// skipping contract metadata, so every definition must refuse undeclared keys.
#[test]
fn all_registered_reject_undeclared_params() {
    ensure_registry();
    let Ok(transformations) = list_transformations() else {
        panic!("listing transformations should succeed");
    };
    let mut accepting = Vec::new();
    for metadata in &transformations {
        let Ok(Some(definition)) = get_transformation(&metadata.name) else {
            panic!("{} should be registered", metadata.name);
        };
        let mut params = accepted_params(metadata);
        params.insert(UNDECLARED_PARAM.to_string(), "1".to_string());
        match definition.validate_params(&params) {
            Err(error) if error.to_string().contains(UNDECLARED_PARAM) => {}
            outcome => accepting.push(format!("{}: {outcome:?}", metadata.name)),
        }
    }
    assert!(
        accepting.is_empty(),
        "undeclared key not refused by name:\n{}",
        accepting.join("\n")
    );
}
