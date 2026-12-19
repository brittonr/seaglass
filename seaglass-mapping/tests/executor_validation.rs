#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for MappingExecutor — validation paths and lazy/eager execution

use polars::prelude::*;
use seaglass_mapping::executor::{MappingExecutor, MappingExecutorError};
use seaglass_types::mapping_schema::*;
use std::sync::Once;

static INIT: Once = Once::new();

fn init() {
    INIT.call_once(|| {
        seaglass_transformations::init::try_init_builtin_transformations()
            .expect("built-in transformations should initialize");
        seaglass_mapping::bridge::register_mapping_transformations().ok();
    });
}

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn string_values<'a>(column: &'a Column, context: &str) -> Vec<&'a str> {
    must_ok(column.str(), context).iter().flatten().collect()
}

fn minimal_document(mappings: Vec<FieldMapping>) -> MappingDocument {
    MappingDocument {
        metadata: MappingMetadata {
            name: "test".to_string(),
            version: "1.0".to_string(),
            description: None,
            author: None,
            created_at: None,
        },
        source: DataEndpoint {
            format: DataFormat::Csv,
            schema: None,
            options: None,
        },
        target: DataEndpoint {
            format: DataFormat::Csv,
            schema: None,
            options: None,
        },
        mappings,
        validation: None,
    }
}

fn doc_with_validation(
    mappings: Vec<FieldMapping>,
    validation: ValidationConfig,
) -> MappingDocument {
    let mut doc = minimal_document(mappings);
    doc.validation = Some(validation);
    doc
}

struct MappingSpec<'a> {
    source: &'a str,
    target: &'a str,
}

fn identity_mapping(column: &str) -> FieldMapping {
    uppercase_mapping(MappingSpec {
        source: column,
        target: column,
    })
}

fn uppercase_mapping(spec: MappingSpec<'_>) -> FieldMapping {
    FieldMapping {
        source_field: FieldReference::Single(spec.source.to_string()),
        target_field: spec.target.to_string(),
        transformation_type: "UpperCase".to_string(),
        params: None,
        where_clause: None,
        output_mode: None,
    }
}

fn sample_df() -> DataFrame {
    must_ok(
        df! {
            "name" => &["Alice", "Bob", "Carol"],
            "age" => &[25i64, 30, 35],
            "city" => &["NYC", "LA", "Chicago"],
        },
        "build sample mapping executor dataframe",
    )
}

#[test]
fn typed_nickel_value_map_executes_on_real_rows_and_rejects_non_string_values() {
    init();
    let source = r#"let M = import "mappings.ncl" in {
        metadata = { name = "Typed ValueMap", version = "1.0" },
        source = { format = "csv" },
        target = { format = "csv" },
        mappings = [
            M.value_map "status" "status_label" {
                active = "enabled",
                "quo\"te\\中" = "v\"\\界",
            } "unknown",
        ],
    }"#;
    let evaluated = seaglass_config_nickel::evaluate_mapping_strict_str(source)
        .expect("typed ValueMap should satisfy strict MappingDocument contract");
    let document: MappingDocument =
        serde_json::from_value(evaluated).expect("strict document should deserialize");
    let input = must_ok(
        df! { "status" => &["active", "unmapped", "quo\"te\\中"] },
        "create typed ValueMap source rows",
    );
    let result = must_ok(
        MappingExecutor::new(document).execute(input),
        "execute typed Nickel ValueMap against actual rows",
    );
    assert_eq!(result.get_column_names(), &["status_label"]);
    assert_eq!(
        string_values(
            must_ok(result.column("status_label"), "get mapped column"),
            "read mapped values"
        ),
        vec!["enabled", "unknown", "v\"\\界"]
    );

    let invalid = source.replace("active = \"enabled\"", "active = 1");
    assert!(
        seaglass_config_nickel::evaluate_mapping_strict_str::<serde_json::Value>(&invalid)
            .is_err(),
        "non-string Nickel mapping values must fail before runtime"
    );
}

// --- Eager execution ---

#[test]
fn execute_uppercase_mapping() {
    init();
    let doc = minimal_document(vec![uppercase_mapping(MappingSpec {
        source: "name",
        target: "name_upper",
    })]);
    let executor = MappingExecutor::new(doc);
    let result = must_ok(
        executor.execute(sample_df()),
        "execute uppercase mapping eagerly",
    );

    let col = must_ok(result.column("name_upper"), "name_upper result column");
    let vals = string_values(col, "name_upper result strings");
    assert_eq!(vals, vec!["ALICE", "BOB", "CAROL"]);
}

#[test]
fn execute_selects_only_target_columns() {
    init();
    let doc = minimal_document(vec![uppercase_mapping(MappingSpec {
        source: "name",
        target: "name_upper",
    })]);
    let executor = MappingExecutor::new(doc);
    let result = must_ok(
        executor.execute(sample_df()),
        "execute single-target mapping",
    );

    assert_eq!(result.width(), 1);
    assert_eq!(result.get_column_names(), &["name_upper"]);
}

#[test]
fn execute_multiple_mappings() {
    init();
    let doc = minimal_document(vec![
        uppercase_mapping(MappingSpec {
            source: "name",
            target: "NAME",
        }),
        uppercase_mapping(MappingSpec {
            source: "city",
            target: "CITY",
        }),
    ]);
    let executor = MappingExecutor::new(doc);
    let result = must_ok(executor.execute(sample_df()), "execute multiple mappings");

    assert_eq!(result.width(), 2);
    assert!(result.column("NAME").is_ok());
    assert!(result.column("CITY").is_ok());
}

// --- Lazy execution ---

#[test]
fn execute_lazy_produces_same_result() {
    init();
    let doc = minimal_document(vec![uppercase_mapping(MappingSpec {
        source: "name",
        target: "name_upper",
    })]);
    let executor = MappingExecutor::new(doc);
    let lazy_result = must_ok(
        executor.execute_lazy(sample_df().lazy()),
        "plan lazy uppercase mapping",
    );
    let result = must_ok(lazy_result.collect(), "collect lazy uppercase mapping");

    let col = must_ok(result.column("name_upper"), "lazy name_upper result column");
    let vals = string_values(col, "lazy name_upper result strings");
    assert_eq!(vals, vec!["ALICE", "BOB", "CAROL"]);
}

// --- Validation: Skip mode ---

#[test]
fn validation_skip_filters_short_names() {
    init();
    let df = must_ok(
        df! {
            "name" => &["Alice", "Bo", "Carol"],
        },
        "build short-name validation dataframe",
    );
    debug_assert!(df.height() > 0, "short-name fixture should have rows");

    let doc = doc_with_validation(
        vec![identity_mapping("name")],
        ValidationConfig {
            on_error: ErrorHandling::Skip,
            validation_rules: Some(vec![ValidationRule {
                field: "name".to_string(),
                rule: MappingCheckType::Length,
                min: None,
                max: None,
                pattern: None,
                min_length: Some(3),
                max_length: None,
                default_value: None,
                message: None,
            }]),
        },
    );

    let executor = MappingExecutor::new(doc);
    let result = must_ok(executor.execute(df), "execute short-name validation");
    assert_eq!(result.height(), 2);
}

// --- Validation: NotNull ---

#[test]
fn validation_not_null_filters_nulls() {
    init();
    let name_series = Series::new("name".into(), &["Alice", "Bob", "Carol"]);
    let score_series: Series = Series::new("score".into(), &[Some("80"), None, Some("90")]);
    let df = must_ok(
        DataFrame::new(3, vec![name_series.into(), score_series.into()]),
        "build not-null validation dataframe",
    );
    debug_assert!(df.height() > 0, "not-null fixture should have rows");

    let doc = doc_with_validation(
        vec![identity_mapping("name"), identity_mapping("score")],
        ValidationConfig {
            on_error: ErrorHandling::Skip,
            validation_rules: Some(vec![ValidationRule {
                field: "score".to_string(),
                rule: MappingCheckType::NotNull,
                min: None,
                max: None,
                pattern: None,
                min_length: None,
                max_length: None,
                default_value: None,
                message: None,
            }]),
        },
    );

    let executor = MappingExecutor::new(doc);
    let result = must_ok(executor.execute(df), "execute not-null validation");
    assert_eq!(result.height(), 2);
}

// --- Validation: Default mode ---

#[test]
fn validation_default_replaces_short_strings() {
    init();
    let df = must_ok(
        df! {
            "val" => &["hello", "hi", "world"],
        },
        "build default-validation dataframe",
    );
    debug_assert!(df.height() > 0, "default fixture should have rows");

    let doc = doc_with_validation(
        vec![identity_mapping("val")],
        ValidationConfig {
            on_error: ErrorHandling::Default,
            validation_rules: Some(vec![ValidationRule {
                field: "val".to_string(),
                rule: MappingCheckType::Length,
                min: None,
                max: None,
                pattern: None,
                min_length: Some(3),
                max_length: None,
                default_value: Some(serde_json::json!("N/A")),
                message: None,
            }]),
        },
    );

    let executor = MappingExecutor::new(doc);
    let result = must_ok(executor.execute(df), "execute default-value validation");
    assert_eq!(result.height(), 3);
}

// --- Validation: Length ---

#[test]
fn validation_length_filters_short_strings() {
    init();
    let df = must_ok(
        df! {
            "code" => &["ABCDE", "AB", "ABCDEF"],
        },
        "build length-validation dataframe",
    );
    debug_assert!(df.height() > 0, "length fixture should have rows");

    let doc = doc_with_validation(
        vec![identity_mapping("code")],
        ValidationConfig {
            on_error: ErrorHandling::Skip,
            validation_rules: Some(vec![ValidationRule {
                field: "code".to_string(),
                rule: MappingCheckType::Length,
                min: None,
                max: None,
                pattern: None,
                min_length: Some(3),
                max_length: Some(5),
                default_value: None,
                message: None,
            }]),
        },
    );

    let executor = MappingExecutor::new(doc);
    let result = must_ok(executor.execute(df), "execute bounded-length validation");
    assert_eq!(result.height(), 1);
}

// --- Validation: Regex ---

#[test]
fn validation_regex_filters_non_matching() {
    init();
    let df = must_ok(
        df! {
            "email" => &["ALICE@TEST.COM", "NOT-AN-EMAIL", "BOB@TEST.COM"],
        },
        "build regex-validation dataframe",
    );
    debug_assert!(df.height() > 0, "regex fixture should have rows");

    let doc = doc_with_validation(
        vec![identity_mapping("email")],
        ValidationConfig {
            on_error: ErrorHandling::Skip,
            validation_rules: Some(vec![ValidationRule {
                field: "email".to_string(),
                rule: MappingCheckType::Regex,
                min: None,
                max: None,
                pattern: Some("@".to_string()),
                min_length: None,
                max_length: None,
                default_value: None,
                message: None,
            }]),
        },
    );

    let executor = MappingExecutor::new(doc);
    let result = must_ok(executor.execute(df), "execute regex validation");
    assert_eq!(result.height(), 2);
}

// --- Validation error paths ---

#[test]
fn validation_regex_without_pattern_errors() {
    init();
    let df = must_ok(df! { "col" => &["A"] }, "build regex error dataframe");
    debug_assert!(df.height() > 0, "regex-error fixture should have rows");
    let doc = doc_with_validation(
        vec![identity_mapping("col")],
        ValidationConfig {
            on_error: ErrorHandling::Skip,
            validation_rules: Some(vec![ValidationRule {
                field: "col".to_string(),
                rule: MappingCheckType::Regex,
                min: None,
                max: None,
                pattern: None,
                min_length: None,
                max_length: None,
                default_value: None,
                message: None,
            }]),
        },
    );

    let executor = MappingExecutor::new(doc);
    let result = executor.execute(df);
    assert!(
        result.is_err(),
        "regex validation without pattern should fail"
    );
}

#[test]
fn validation_range_without_bounds_errors() {
    init();
    let df = must_ok(df! { "val" => &["1"] }, "build range error dataframe");
    debug_assert!(df.height() > 0, "range-error fixture should have rows");
    let doc = doc_with_validation(
        vec![identity_mapping("val")],
        ValidationConfig {
            on_error: ErrorHandling::Skip,
            validation_rules: Some(vec![ValidationRule {
                field: "val".to_string(),
                rule: MappingCheckType::Range,
                min: None,
                max: None,
                pattern: None,
                min_length: None,
                max_length: None,
                default_value: None,
                message: None,
            }]),
        },
    );

    let executor = MappingExecutor::new(doc);
    let result = executor.execute(df);
    assert!(result.is_err());
}

#[test]
fn validation_length_without_bounds_errors() {
    init();
    let df = must_ok(df! { "s" => &["ABC"] }, "build length error dataframe");
    debug_assert!(df.height() > 0, "length-error fixture should have rows");
    let doc = doc_with_validation(
        vec![identity_mapping("s")],
        ValidationConfig {
            on_error: ErrorHandling::Skip,
            validation_rules: Some(vec![ValidationRule {
                field: "s".to_string(),
                rule: MappingCheckType::Length,
                min: None,
                max: None,
                pattern: None,
                min_length: None,
                max_length: None,
                default_value: None,
                message: None,
            }]),
        },
    );

    let executor = MappingExecutor::new(doc);
    let result = executor.execute(df);
    assert!(result.is_err());
}

#[test]
fn validation_default_without_default_value_errors() {
    init();
    let df = must_ok(df! { "val" => &["10"] }, "build missing-default dataframe");
    debug_assert!(df.height() > 0, "missing-default fixture should have rows");
    let doc = doc_with_validation(
        vec![identity_mapping("val")],
        ValidationConfig {
            on_error: ErrorHandling::Default,
            validation_rules: Some(vec![ValidationRule {
                field: "val".to_string(),
                rule: MappingCheckType::Range,
                min: Some(0.0),
                max: Some(100.0),
                pattern: None,
                min_length: None,
                max_length: None,
                default_value: None,
                message: None,
            }]),
        },
    );

    let executor = MappingExecutor::new(doc);
    let result = executor.execute(df);
    assert!(result.is_err());
}

// --- Summary ---

#[test]
fn summary_includes_transform_types() {
    let doc = minimal_document(vec![
        uppercase_mapping(MappingSpec {
            source: "a",
            target: "A",
        }),
        uppercase_mapping(MappingSpec {
            source: "b",
            target: "B",
        }),
    ]);
    let executor = MappingExecutor::new(doc);
    let summary = executor.summary();
    assert!(summary.transform_types.contains(&"UpperCase".to_string()));
    assert_eq!(summary.transform_types.len(), 2);
}

#[test]
fn summary_source_and_target_fields() {
    let doc = minimal_document(vec![uppercase_mapping(MappingSpec {
        source: "name",
        target: "NAME",
    })]);
    let executor = MappingExecutor::new(doc);
    let summary = executor.summary();
    assert_eq!(summary.source_fields, vec!["name"]);
    assert_eq!(summary.target_fields, vec!["NAME"]);
}

// --- Error display ---

#[test]
fn error_display_covers_all_variants() {
    let errors: Vec<MappingExecutorError> = vec![
        MappingExecutorError::ValidationError("bad".to_string()),
        MappingExecutorError::MissingSourceField("col".to_string()),
        MappingExecutorError::TypeMismatch {
            expected: "String".to_string(),
            actual: "Int64".to_string(),
        },
        MappingExecutorError::ExecutionError("boom".to_string()),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
    }
}
