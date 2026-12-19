#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use calamine::{Reader as CalamineReader, Xlsx, open_workbook};
use polars::prelude::*;
use seaglass_pipeline::executor::ExecutorError;
use seaglass_pipeline::executor::transformations::row_ops::{
    ExportSink, ExportSinkRequest, apply_deduplicate_transformation, apply_export_transformation,
    apply_export_transformation_with_sink, apply_filter_transformation, apply_sort_transformation,
    build_export_config, validate_export_sink_policy,
};
use seaglass_pipeline::lazy_execution::ExportOperations;
use seaglass_types::pipeline::transformation::Transformation;
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
#[path = "support/output_path.rs"]
mod output_path;

const EXPORT_ALICE_AGE: i32 = 30;
const EXPORT_BOB_AGE: i32 = 25;
const EXPORT_SINK_EXPECTED_CALLS: usize = 1;
const EXPORT_SINK_TEST_ROW_COUNT: usize = 1;
const EXPORT_SINK_FAILURE_MESSAGE: &str = "export sink rejected request";

struct TransformDef<'a> {
    type_name: &'a str,
    column: &'a str,
    params: Option<HashMap<String, String>>,
}

fn transformation(def: TransformDef<'_>) -> Transformation {
    let mut t = Transformation::new(def.type_name, def.column, "");
    t.params = def.params;
    t.enabled = true;
    t
}

fn data_frame_or_return(result: PolarsResult<DataFrame>, context: &str) -> Option<DataFrame> {
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn filter_result_or_return(df: DataFrame, t: &Transformation, context: &str) -> Option<DataFrame> {
    let result = apply_filter_transformation(df, t);
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn sort_result_or_return(df: DataFrame, t: &Transformation, context: &str) -> Option<DataFrame> {
    let result = apply_sort_transformation(df, t);
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn deduplicate_result_or_return(
    df: DataFrame,
    t: &Transformation,
    context: &str,
) -> Option<DataFrame> {
    let result = apply_deduplicate_transformation(df, t);
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn export_result_or_return(df: DataFrame, t: &Transformation, context: &str) -> Option<DataFrame> {
    let result = apply_export_transformation(df, t);
    assert!(result.is_ok(), "{context}: {result:?}");
    result.ok()
}

fn export_config_or_return(
    t: &Transformation,
    context: &str,
) -> Option<
    impl std::ops::Deref<Target = seaglass_pipeline::executor::transformations::row_ops::ExportConfig>,
> {
    let result = build_export_config(t);
    assert!(result.is_ok(), "{context}");
    result.ok().map(Box::new)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RecordedExport {
    output_path: String,
    format: String,
    row_count: usize,
    overwrite: bool,
}

#[derive(Debug, Default)]
struct RecordingExportSink {
    records: Vec<RecordedExport>,
}

impl ExportSink for RecordingExportSink {
    fn export(
        &mut self,
        request: ExportSinkRequest<'_>,
    ) -> Result<seaglass_platform_core::download::payload::Exported<()>, ExecutorError> {
        self.records.push(RecordedExport {
            output_path: request.config.output_path.display().to_string(),
            format: request.config.format.clone(),
            row_count: request.dataframe.height(),
            overwrite: request.config.overwrite,
        });
        Ok(if request.config.format == "csv" {
            seaglass_platform_core::download::payload::Exported::csv(
                (),
                seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape,
            )
        } else {
            seaglass_platform_core::download::payload::Exported::other(())
        })
    }
}

#[derive(Debug, Default)]
struct FailingExportSink;

impl ExportSink for FailingExportSink {
    fn export(
        &mut self,
        _request: ExportSinkRequest<'_>,
    ) -> Result<seaglass_platform_core::download::payload::Exported<()>, ExecutorError> {
        Err(ExecutorError::TransformationFailed(
            EXPORT_SINK_FAILURE_MESSAGE.to_string(),
        ))
    }
}

struct RelativeTempDir<'a> {
    prefix: &'a str,
    context: &'a str,
}

fn relative_temp_dir_or_return(request: RelativeTempDir<'_>) -> Option<TempDir> {
    output_path::temp_dir_or_return(output_path::RelativeTempDir {
        prefix: request.prefix,
        context: request.context,
    })
}

struct RelativeOutputPath<'a> {
    filename: &'a str,
    context: &'a str,
}

fn relative_output_path_or_return(
    temp: &TempDir,
    request: RelativeOutputPath<'_>,
) -> Option<PathBuf> {
    output_path::relative_file_or_return(
        temp,
        output_path::RelativeFile {
            filename: request.filename,
            context: request.context,
        },
    )
}

struct ColumnLookup<'a> {
    name: &'a str,
    context: &'a str,
}

fn column_or_return<'a>(df: &'a DataFrame, lookup: ColumnLookup<'_>) -> Option<&'a Column> {
    let result = df.column(lookup.name);
    assert!(result.is_ok(), "{}", lookup.context);
    result.ok()
}

fn i32_values_or_return(df: &DataFrame, lookup: ColumnLookup<'_>) -> Option<Vec<i32>> {
    let column = column_or_return(
        df,
        ColumnLookup {
            name: lookup.name,
            context: lookup.context,
        },
    )?;
    let ints_result = column.i32();
    assert!(ints_result.is_ok(), "{}", lookup.context);
    let Ok(ints) = ints_result else {
        return None;
    };
    Some(ints.into_no_null_iter().collect())
}

fn string_value_or_return(
    df: &DataFrame,
    name: &str,
    row_index: usize,
    context: &str,
) -> Option<String> {
    let column = column_or_return(df, ColumnLookup { name, context })?;
    let strings_result = column.str();
    assert!(strings_result.is_ok(), "{context}");
    let Ok(strings) = strings_result else {
        return None;
    };
    let value = strings.get(row_index);
    assert!(value.is_some(), "{context}");
    value.map(ToString::to_string)
}

fn string_values_or_return(df: &DataFrame, lookup: ColumnLookup<'_>) -> Option<Vec<String>> {
    assert!(
        !lookup.name.is_empty(),
        "string column lookup should be named"
    );
    assert!(
        !lookup.context.is_empty(),
        "string column lookup should explain context"
    );
    let column = column_or_return(
        df,
        ColumnLookup {
            name: lookup.name,
            context: lookup.context,
        },
    )?;
    let strings_result = column.str();
    assert!(strings_result.is_ok(), "{}", lookup.context);
    let Ok(strings) = strings_result else {
        return None;
    };
    Some(strings.iter().flatten().map(ToString::to_string).collect())
}

struct FileWrite<'a> {
    contents: &'a str,
    context: &'a str,
}

fn write_file_or_return(path: &std::path::Path, write: FileWrite<'_>) -> Option<()> {
    let result = std::fs::write(path, write.contents);
    assert!(result.is_ok(), "{}", write.context);
    result.ok()
}

fn read_file_or_return(path: &std::path::Path, context: &str) -> Option<String> {
    let result = std::fs::read_to_string(path);
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn export_params(output_path: &Path, format: &str) -> HashMap<String, String> {
    let mut params = HashMap::new();
    params.insert(
        "output_path".to_string(),
        output_path.to_string_lossy().into_owned(),
    );
    params.insert("format".to_string(), format.to_string());
    if format == "csv" {
        params.insert("csv_delimiter".to_string(), "comma".to_string());
    }
    params
}

fn assert_dataframe_preserved(returned: &DataFrame, expected: &DataFrame) {
    assert_eq!(returned.height(), expected.height());
    assert_eq!(returned.width(), expected.width());
    assert!(returned.equals_missing(expected));
}

fn read_parquet_or_return(path: &Path, context: &str) -> Option<DataFrame> {
    let file_result = File::open(path);
    assert!(file_result.is_ok(), "{context}");
    let Ok(file) = file_result else {
        return None;
    };
    let read_result = ParquetReader::new(file).finish();
    assert!(read_result.is_ok(), "{context}");
    read_result.ok()
}

fn read_xlsx_rows_or_return(path: &Path, context: &str) -> Option<Vec<Vec<String>>> {
    let workbook_result: Result<Xlsx<_>, _> = open_workbook(path);
    assert!(workbook_result.is_ok(), "{context}");
    let Ok(mut workbook) = workbook_result else {
        return None;
    };
    let Some(range_result) = workbook.worksheet_range_at(0) else {
        assert!(workbook.worksheet_range_at(0).is_some(), "{context}");
        return None;
    };
    assert!(range_result.is_ok(), "{context}");
    let Ok(range) = range_result else {
        return None;
    };
    Some(
        range
            .rows()
            .map(|row| row.iter().map(ToString::to_string).collect())
            .collect(),
    )
}

// --- apply_filter_transformation ---

#[test]
fn filter_keeps_matching_rows() {
    let Some(df) = data_frame_or_return(
        df!(
            "name" => ["Alice", "Bob", "Charlie"],
            "age" => [30i32, 25, 35]
        ),
        "filter fixture should build",
    ) else {
        return;
    };

    let mut t = transformation(TransformDef {
        type_name: "Filter",
        column: "",
        params: None,
    });
    t.where_clause = Some("age > 28".to_string());

    let Some(result) = filter_result_or_return(df, &t, "filter should succeed") else {
        return;
    };
    assert_eq!(result.height(), 2); // Alice and Charlie
    assert_eq!(result.width(), 2);
}

#[test]
fn filter_empty_result() {
    let Some(df) = data_frame_or_return(df!("x" => [1i32, 2, 3]), "filter empty fixture") else {
        return;
    };
    let mut t = transformation(TransformDef {
        type_name: "Filter",
        column: "",
        params: None,
    });
    t.where_clause = Some("x > 100".to_string());

    let Some(result) = filter_result_or_return(df, &t, "empty filter should succeed") else {
        return;
    };
    assert_eq!(result.height(), 0);
}

#[test]
fn filter_no_where_clause_errors() {
    let Some(df) = data_frame_or_return(df!("x" => [1i32]), "filter error fixture") else {
        return;
    };
    let t = transformation(TransformDef {
        type_name: "Filter",
        column: "",
        params: None,
    });
    assert!(apply_filter_transformation(df, &t).is_err());
}

#[test]
fn filter_from_params_where_clause() {
    let Some(df) = data_frame_or_return(df!("age" => [10i32, 20, 30]), "params where fixture")
    else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("where_clause".to_string(), "age > 15".to_string());
    let t = transformation(TransformDef {
        type_name: "Filter",
        column: "",
        params: Some(params),
    });
    let Some(result) = filter_result_or_return(df, &t, "params where_clause filter should succeed")
    else {
        return;
    };
    assert_eq!(result.height(), 2);
}

#[test]
fn filter_from_params_condition() {
    let Some(df) = data_frame_or_return(df!("age" => [10i32, 20, 30]), "condition fixture") else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("condition".to_string(), "age > 15".to_string());
    let t = transformation(TransformDef {
        type_name: "Filter",
        column: "",
        params: Some(params),
    });
    let Some(result) = filter_result_or_return(df, &t, "params condition filter should succeed")
    else {
        return;
    };
    assert_eq!(result.height(), 2);
}

#[test]
fn filter_predicate_sources_are_mutually_exclusive() {
    let Some(df) = data_frame_or_return(df!("age" => [10i32, 20, 30]), "predicate fixture") else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("condition".to_string(), "age > 25".to_string());
    let mut t = transformation(TransformDef {
        type_name: "Filter",
        column: "",
        params: Some(params),
    });
    t.where_clause = Some("age > 15".to_string());
    let error = apply_filter_transformation(df, &t)
        .expect_err("a top-level predicate and params predicate conflict");
    assert!(
        error
            .to_string()
            .contains("cannot be combined with params.condition or params.where_clause"),
        "{error}"
    );

    let Some(df) = data_frame_or_return(df!("age" => [10i32, 20, 30]), "params fixture") else {
        return;
    };
    let mut t = transformation(TransformDef {
        type_name: "Filter",
        column: "",
        params: Some(HashMap::from([
            ("condition".to_string(), "age > 25".to_string()),
            ("where_clause".to_string(), "age > 15".to_string()),
        ])),
    });
    t.where_clause = None;
    let error = apply_filter_transformation(df, &t).expect_err("the params spellings conflict");
    assert!(error.to_string().contains("cannot be combined"), "{error}");
}
#[test]
fn filter_replay_preserves_matching_row_sequence() {
    let filter_once = || {
        let Some(df) = data_frame_or_return(
            df!("id" => ["r1", "r2", "r3", "r4"], "keep" => [true, false, true, true]),
            "filter replay fixture",
        ) else {
            return Vec::new();
        };
        let mut t = transformation(TransformDef {
            type_name: "Filter",
            column: "",
            params: None,
        });
        t.where_clause = Some("keep = true".to_string());
        let Some(result) = filter_result_or_return(df, &t, "filter replay should succeed") else {
            return Vec::new();
        };
        string_values_or_return(
            &result,
            ColumnLookup {
                name: "id",
                context: "filtered ids should be strings",
            },
        )
        .unwrap_or_default()
    };

    let first = filter_once();
    assert_eq!(first, vec!["r1", "r3", "r4"]);
    assert_eq!(first, filter_once());
}

// --- apply_sort_transformation ---

#[test]
fn sort_ascending() {
    let Some(df) = data_frame_or_return(df!("v" => [3i32, 1, 2]), "sort asc fixture") else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("by".to_string(), r#"["v"]"#.to_string());
    params.insert("descending".to_string(), r#"[false]"#.to_string());
    let t = transformation(TransformDef {
        type_name: "Sort",
        column: "",
        params: Some(params),
    });

    let Some(result) = sort_result_or_return(df, &t, "ascending sort should succeed") else {
        return;
    };
    let Some(values) = i32_values_or_return(
        &result,
        ColumnLookup {
            name: "v",
            context: "sorted v column should be i32",
        },
    ) else {
        return;
    };
    assert_eq!(result.height(), 3);
    assert_eq!(values, vec![1, 2, 3]);
}

#[test]
fn sort_descending() {
    let Some(df) = data_frame_or_return(df!("v" => [1i32, 3, 2]), "sort desc fixture") else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("by".to_string(), r#"["v"]"#.to_string());
    params.insert("descending".to_string(), r#"[true]"#.to_string());
    let t = transformation(TransformDef {
        type_name: "Sort",
        column: "",
        params: Some(params),
    });

    let Some(result) = sort_result_or_return(df, &t, "descending sort should succeed") else {
        return;
    };
    let Some(values) = i32_values_or_return(
        &result,
        ColumnLookup {
            name: "v",
            context: "sorted v column should be i32",
        },
    ) else {
        return;
    };
    assert_eq!(result.height(), 3);
    assert_eq!(values, vec![3, 2, 1]);
}

#[test]
fn sort_missing_by_param_errors() {
    let Some(df) = data_frame_or_return(df!("v" => [1i32]), "missing by fixture") else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("descending".to_string(), r#"[false]"#.to_string());
    let t = transformation(TransformDef {
        type_name: "Sort",
        column: "",
        params: Some(params),
    });

    assert!(apply_sort_transformation(df, &t).is_err());
}

#[test]
fn sort_missing_descending_param_errors() {
    let Some(df) = data_frame_or_return(df!("v" => [1i32]), "missing descending fixture") else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("by".to_string(), r#"["v"]"#.to_string());
    let t = transformation(TransformDef {
        type_name: "Sort",
        column: "",
        params: Some(params),
    });

    assert!(apply_sort_transformation(df, &t).is_err());
}

#[test]
fn sort_mismatched_array_lengths_errors() {
    let Some(df) = data_frame_or_return(df!("a" => [1i32], "b" => [2i32]), "sort mismatch fixture")
    else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("by".to_string(), r#"["a", "b"]"#.to_string());
    params.insert("descending".to_string(), r#"[false]"#.to_string());
    let t = transformation(TransformDef {
        type_name: "Sort",
        column: "",
        params: Some(params),
    });

    assert!(apply_sort_transformation(df, &t).is_err());
}

#[test]
fn sort_no_params_errors() {
    let Some(df) = data_frame_or_return(df!("v" => [1i32]), "sort no params fixture") else {
        return;
    };
    let t = transformation(TransformDef {
        type_name: "Sort",
        column: "",
        params: None,
    });
    assert!(apply_sort_transformation(df, &t).is_err());
}

#[test]
fn sort_multi_column() {
    let Some(df) = data_frame_or_return(
        df!(
            "a" => [1i32, 2, 1, 2],
            "b" => [20i32, 10, 10, 20]
        ),
        "sort multi-column fixture",
    ) else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("by".to_string(), r#"["a", "b"]"#.to_string());
    params.insert("descending".to_string(), r#"[false, false]"#.to_string());
    let t = transformation(TransformDef {
        type_name: "Sort",
        column: "",
        params: Some(params),
    });

    let Some(result) = sort_result_or_return(df, &t, "multi-column sort should succeed") else {
        return;
    };
    let Some(a_values) = i32_values_or_return(
        &result,
        ColumnLookup {
            name: "a",
            context: "sorted a column should be i32",
        },
    ) else {
        return;
    };
    let Some(b_values) = i32_values_or_return(
        &result,
        ColumnLookup {
            name: "b",
            context: "sorted b column should be i32",
        },
    ) else {
        return;
    };
    assert_eq!(a_values, vec![1, 1, 2, 2]);
    assert_eq!(b_values, vec![10, 20, 10, 20]);
}

#[test]
fn sort_replay_keeps_equal_key_rows_stable() {
    let sort_once = || {
        let Some(df) = data_frame_or_return(
            df!("key" => [2i32, 1, 1, 2, 1], "id" => ["r1", "r2", "r3", "r4", "r5"]),
            "sort replay fixture",
        ) else {
            return Vec::new();
        };
        let mut params = HashMap::new();
        params.insert("by".to_string(), r#"["key"]"#.to_string());
        params.insert("descending".to_string(), r#"[false]"#.to_string());
        let t = transformation(TransformDef {
            type_name: "Sort",
            column: "",
            params: Some(params),
        });
        let Some(result) = sort_result_or_return(df, &t, "sort replay should succeed") else {
            return Vec::new();
        };
        string_values_or_return(
            &result,
            ColumnLookup {
                name: "id",
                context: "sorted ids should be strings",
            },
        )
        .unwrap_or_default()
    };

    let first = sort_once();
    assert_eq!(first, vec!["r2", "r3", "r5", "r1", "r4"]);
    assert_eq!(first, sort_once());
}

#[test]
fn sort_missing_nulls_last_defaults_to_true() {
    let Some(df) = data_frame_or_return(
        df!("v" => [Some(2i32), None, Some(1i32)]),
        "missing nulls_last fixture",
    ) else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("by".to_string(), r#"["v"]"#.to_string());
    params.insert("descending".to_string(), r#"[false]"#.to_string());
    let t = transformation(TransformDef {
        type_name: "Sort",
        column: "",
        params: Some(params),
    });

    let Some(result) = sort_result_or_return(df, &t, "missing nulls_last should default true")
    else {
        return;
    };
    let Some(column) = column_or_return(
        &result,
        ColumnLookup {
            name: "v",
            context: "sorted nullable column should exist",
        },
    ) else {
        return;
    };
    let ints_result = column.i32();
    assert!(ints_result.is_ok(), "sorted nullable column should be i32");
    let Ok(ints) = ints_result else {
        return;
    };
    let values: Vec<Option<i32>> = ints.iter().collect();
    assert_eq!(values, vec![Some(1), Some(2), None]);
}

#[test]
fn sort_invalid_nulls_last_errors() {
    let Some(df) = data_frame_or_return(df!("v" => [1i32, 2]), "invalid nulls_last fixture") else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("by".to_string(), r#"["v"]"#.to_string());
    params.insert("descending".to_string(), r#"[false]"#.to_string());
    params.insert("nulls_last".to_string(), "maybe".to_string());
    let t = transformation(TransformDef {
        type_name: "Sort",
        column: "",
        params: Some(params),
    });

    let error_result = apply_sort_transformation(df, &t);
    assert!(error_result.is_err(), "invalid nulls_last should fail");
    let Err(error) = error_result else {
        return;
    };
    assert!(error.to_string().contains("nulls_last"));
}

// --- apply_deduplicate_transformation ---

#[test]
fn deduplicate_removes_exact_duplicates() {
    let Some(df) = data_frame_or_return(
        df!(
            "a" => [1i32, 2, 1, 3, 2],
            "b" => ["x", "y", "x", "z", "y"]
        ),
        "deduplicate exact fixture",
    ) else {
        return;
    };
    let t = transformation(TransformDef {
        type_name: "Deduplicate",
        column: "",
        params: None,
    });

    let Some(result) = deduplicate_result_or_return(df, &t, "deduplicate should succeed") else {
        return;
    };
    assert_eq!(result.height(), 3);
    assert_eq!(result.width(), 2);
}

#[test]
fn deduplicate_with_subset() {
    let Some(df) = data_frame_or_return(
        df!(
            "a" => [1i32, 2, 1, 3],
            "b" => ["x", "y", "z", "w"]
        ),
        "deduplicate subset fixture",
    ) else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("subset".to_string(), r#"["a"]"#.to_string());
    let t = transformation(TransformDef {
        type_name: "Deduplicate",
        column: "",
        params: Some(params),
    });

    let Some(result) = deduplicate_result_or_return(df, &t, "subset deduplicate should succeed")
    else {
        return;
    };
    assert_eq!(result.height(), 3);
    assert_eq!(result.width(), 2);
}

#[test]
fn deduplicate_keep_last_with_subset() {
    let Some(df) = data_frame_or_return(
        df!(
            "a" => [1i32, 1, 1],
            "b" => ["first", "middle", "last"]
        ),
        "deduplicate keep last fixture",
    ) else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("keep".to_string(), "last".to_string());
    params.insert("subset".to_string(), r#"["a"]"#.to_string());
    let t = transformation(TransformDef {
        type_name: "Deduplicate",
        column: "",
        params: Some(params),
    });

    let Some(result) = deduplicate_result_or_return(df, &t, "keep last deduplicate should succeed")
    else {
        return;
    };
    assert_eq!(result.height(), 1);
    let Some(value) = string_value_or_return(&result, "b", 0, "keep last result should expose b")
    else {
        return;
    };
    assert_eq!(value, "last");
}

#[test]
fn deduplicate_replay_preserves_retained_row_sequence() {
    let deduplicate_once = || {
        let Some(df) = data_frame_or_return(
            df!("key" => [1i32, 2, 1, 3, 2], "id" => ["r1", "r2", "r3", "r4", "r5"]),
            "deduplicate replay fixture",
        ) else {
            return Vec::new();
        };
        let mut params = HashMap::new();
        params.insert("subset".to_string(), r#"["key"]"#.to_string());
        let t = transformation(TransformDef {
            type_name: "Deduplicate",
            column: "",
            params: Some(params),
        });
        let Some(result) =
            deduplicate_result_or_return(df, &t, "deduplicate replay should succeed")
        else {
            return Vec::new();
        };
        string_values_or_return(
            &result,
            ColumnLookup {
                name: "id",
                context: "deduplicated ids should be strings",
            },
        )
        .unwrap_or_default()
    };

    let first = deduplicate_once();
    assert_eq!(first, vec!["r1", "r2", "r4"]);
    assert_eq!(first, deduplicate_once());
}

#[test]
fn deduplicate_keep_none() {
    let Some(df) = data_frame_or_return(
        df!(
            "a" => [1i32, 2, 1, 3],
            "b" => ["x", "y", "x", "w"]
        ),
        "deduplicate keep none fixture",
    ) else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("keep".to_string(), "none".to_string());
    let t = transformation(TransformDef {
        type_name: "Deduplicate",
        column: "",
        params: Some(params),
    });

    let Some(result) = deduplicate_result_or_return(df, &t, "keep none deduplicate should succeed")
    else {
        return;
    };
    assert_eq!(result.height(), 2);
    assert_eq!(result.width(), 2);
}

#[test]
fn deduplicate_no_duplicates_unchanged() {
    let Some(df) = data_frame_or_return(df!("a" => [1i32, 2, 3]), "deduplicate unchanged fixture")
    else {
        return;
    };
    let t = transformation(TransformDef {
        type_name: "Deduplicate",
        column: "",
        params: None,
    });

    let Some(result) = deduplicate_result_or_return(df, &t, "deduplicate should keep unique rows")
    else {
        return;
    };
    assert_eq!(result.height(), 3);
}

#[test]
fn deduplicate_invalid_keep_errors() {
    let Some(df) = data_frame_or_return(df!("a" => [1i32, 1]), "invalid keep fixture") else {
        return;
    };
    let mut params = HashMap::new();
    params.insert("keep".to_string(), "middle".to_string());
    let t = transformation(TransformDef {
        type_name: "Deduplicate",
        column: "",
        params: Some(params),
    });

    let error_result = apply_deduplicate_transformation(df, &t);
    assert!(error_result.is_err(), "invalid keep should fail");
    let Err(error) = error_result else {
        return;
    };
    assert!(
        error
            .to_string()
            .contains("invalid transformation parameter `keep`"),
        "unexpected deduplicate error: {error}"
    );
}

// --- build_export_config ---

#[test]
fn export_config_extracts_params() {
    let mut params = HashMap::new();
    params.insert("output_path".to_string(), "target/tmp/out.csv".to_string());
    params.insert("format".to_string(), "csv".to_string());
    params.insert("csv_delimiter".to_string(), "comma".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    let Some(config) = export_config_or_return(&t, "export config should build") else {
        return;
    };
    assert_eq!(
        config.output_path.display().to_string(),
        "target/tmp/out.csv"
    );
    assert_eq!(config.format, "csv");
    assert!(!config.overwrite);
}

#[test]
fn export_config_overwrite_false() {
    let mut params = HashMap::new();
    params.insert("output_path".to_string(), "target/tmp/out.csv".to_string());
    params.insert("format".to_string(), "csv".to_string());
    params.insert("csv_delimiter".to_string(), "comma".to_string());
    params.insert("overwrite".to_string(), "false".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    let Some(config) = export_config_or_return(&t, "overwrite=false config should build") else {
        return;
    };
    assert!(!config.overwrite);
}

#[test]
fn export_config_non_csv_skips_delimiter() {
    let mut params = HashMap::new();
    params.insert("output_path".to_string(), "target/tmp/out.json".to_string());
    params.insert("format".to_string(), "json".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    let Some(config) = export_config_or_return(&t, "json export config should build") else {
        return;
    };
    assert_eq!(config.format, "json");
}

#[test]
fn export_config_missing_output_path_errors() {
    let mut params = HashMap::new();
    params.insert("format".to_string(), "csv".to_string());
    params.insert("csv_delimiter".to_string(), "comma".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    assert!(build_export_config(&t).is_err());
}

#[test]
fn export_config_missing_format_defaults_to_csv_with_required_delimiter() {
    let mut params = HashMap::new();
    params.insert("output_path".to_string(), "target/tmp/out.csv".to_string());
    params.insert("csv_delimiter".to_string(), "comma".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    let Some(config) = export_config_or_return(&t, "missing format should default to csv") else {
        return;
    };
    assert_eq!(config.format, "csv");
}

#[test]
fn export_config_csv_missing_delimiter_errors() {
    let mut params = HashMap::new();
    params.insert("output_path".to_string(), "target/tmp/out.csv".to_string());
    params.insert("format".to_string(), "csv".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    assert!(build_export_config(&t).is_err());
}

#[test]
fn export_config_invalid_overwrite_errors() {
    let mut params = HashMap::new();
    params.insert("output_path".to_string(), "target/tmp/out.csv".to_string());
    params.insert("format".to_string(), "csv".to_string());
    params.insert("csv_delimiter".to_string(), "comma".to_string());
    params.insert("overwrite".to_string(), "maybe".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    let error_result = build_export_config(&t);
    assert!(error_result.is_err(), "invalid overwrite should fail");
    let Err(error) = error_result else {
        return;
    };
    assert!(error.to_string().contains("overwrite"));
}

#[test]
fn export_config_no_params_errors() {
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: None,
    });
    assert!(build_export_config(&t).is_err());
}

#[test]
fn export_transformation_with_sink_records_request_without_default_file_io() {
    let Some(temp) = relative_temp_dir_or_return(RelativeTempDir {
        prefix: "row-ops-explicit-sink-",
        context: "temp dir should build for explicit export sink test",
    }) else {
        return;
    };
    let Some(output_path) = relative_output_path_or_return(
        &temp,
        RelativeOutputPath {
            filename: "out.csv",
            context: "explicit sink export path should be relative",
        },
    ) else {
        return;
    };
    let Some(df) = data_frame_or_return(df!("name" => ["alice"]), "explicit sink fixture") else {
        return;
    };
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(export_params(&output_path, "csv")),
    });
    let mut sink = RecordingExportSink::default();

    let result = apply_export_transformation_with_sink(df.clone(), &t, &mut sink);

    assert!(
        result.is_ok(),
        "explicit sink export should succeed: {result:?}"
    );
    let Ok(returned) = result else {
        return;
    };
    assert_dataframe_preserved(&returned, &df);
    assert_eq!(sink.records.len(), EXPORT_SINK_EXPECTED_CALLS);
    let record = &sink.records[0];
    assert_eq!(record.format, "csv");
    assert_eq!(record.output_path, output_path.display().to_string());
    assert_eq!(record.row_count, EXPORT_SINK_TEST_ROW_COUNT);
    assert!(!record.overwrite);
    assert!(!output_path.exists(), "fake sink must not perform file I/O");
}

#[test]
fn export_transformation_with_sink_propagates_adapter_failure_without_default_file_io() {
    let Some(temp) = relative_temp_dir_or_return(RelativeTempDir {
        prefix: "row-ops-failing-sink-",
        context: "temp dir should build for failing export sink test",
    }) else {
        return;
    };
    let Some(output_path) = relative_output_path_or_return(
        &temp,
        RelativeOutputPath {
            filename: "out.csv",
            context: "failing sink export path should be relative",
        },
    ) else {
        return;
    };
    let Some(df) = data_frame_or_return(df!("name" => ["alice"]), "failing sink fixture") else {
        return;
    };
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(export_params(&output_path, "csv")),
    });
    let mut sink = FailingExportSink;

    let result = apply_export_transformation_with_sink(df, &t, &mut sink);

    assert!(result.is_err(), "failing sink should fail the export");
    let Err(error) = result else {
        return;
    };
    assert!(error.to_string().contains(EXPORT_SINK_FAILURE_MESSAGE));
    assert!(
        !output_path.exists(),
        "failing fake sink must not create default output"
    );
}

#[test]
fn export_existing_file_requires_overwrite_true() {
    let Some(temp) = relative_temp_dir_or_return(RelativeTempDir {
        prefix: "row-ops-overwrite-",
        context: "temp dir should build for export overwrite test",
    }) else {
        return;
    };
    let Some(output_path) = relative_output_path_or_return(
        &temp,
        RelativeOutputPath {
            filename: "out.csv",
            context: "overwrite export path should be relative",
        },
    ) else {
        return;
    };
    let Some(()) = write_file_or_return(
        &output_path,
        FileWrite {
            contents: "sentinel",
            context: "sentinel file should write",
        },
    ) else {
        return;
    };

    let Some(df) = data_frame_or_return(df!("name" => ["alice"]), "export overwrite fixture")
    else {
        return;
    };
    let mut params = HashMap::new();
    params.insert(
        "output_path".to_string(),
        output_path.to_string_lossy().into_owned(),
    );
    params.insert("format".to_string(), "csv".to_string());
    params.insert("csv_delimiter".to_string(), "comma".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    let error_result = apply_export_transformation(df, &t);
    assert!(
        error_result.is_err(),
        "existing file should not be overwritten by default"
    );
    let Err(error) = error_result else {
        return;
    };
    assert!(error.to_string().contains("overwrite=true"));
    let Some(contents) = read_file_or_return(&output_path, "sentinel file should still exist")
    else {
        return;
    };
    assert_eq!(contents, "sentinel");
}

#[test]
fn export_json_writes_valid_json_array() {
    let Some(temp) = relative_temp_dir_or_return(RelativeTempDir {
        prefix: "row-ops-json-",
        context: "temp dir should build for json export test",
    }) else {
        return;
    };
    let Some(output_path) = relative_output_path_or_return(
        &temp,
        RelativeOutputPath {
            filename: "out.json",
            context: "json export path should be relative",
        },
    ) else {
        return;
    };

    let Some(df) = data_frame_or_return(
        df!(
            "name" => ["alice", "bob"],
            "age" => [30i32, 25]
        ),
        "json export fixture",
    ) else {
        return;
    };
    let mut params = HashMap::new();
    params.insert(
        "output_path".to_string(),
        output_path.to_string_lossy().into_owned(),
    );
    params.insert("format".to_string(), "json".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    let Some(returned) = export_result_or_return(df.clone(), &t, "json export should succeed")
    else {
        return;
    };
    assert_dataframe_preserved(&returned, &df);

    let Some(content) = read_file_or_return(&output_path, "json export file should be readable")
    else {
        return;
    };
    let parsed_result: Result<serde_json::Value, _> = serde_json::from_str(&content);
    assert!(parsed_result.is_ok(), "json export should parse");
    let Ok(parsed) = parsed_result else {
        return;
    };
    let rows_option = parsed.as_array();
    assert!(rows_option.is_some(), "json export should be an array");
    let Some(rows) = rows_option else {
        return;
    };
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["name"], "alice");
    assert_eq!(rows[1]["age"], 25);
}

#[test]
fn export_csv_writes_delimited_file_and_preserves_dataframe() {
    let Some(temp) = relative_temp_dir_or_return(RelativeTempDir {
        prefix: "row-ops-csv-",
        context: "temp dir should build for csv export test",
    }) else {
        return;
    };
    let Some(output_path) = relative_output_path_or_return(
        &temp,
        RelativeOutputPath {
            filename: "out.csv",
            context: "csv export path should be relative",
        },
    ) else {
        return;
    };
    let Some(df) = data_frame_or_return(
        df!("name" => ["alice", "bob"], "age" => [EXPORT_ALICE_AGE, EXPORT_BOB_AGE]),
        "csv export fixture",
    ) else {
        return;
    };
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(export_params(&output_path, "csv")),
    });

    let Some(returned) = export_result_or_return(df.clone(), &t, "csv export should succeed")
    else {
        return;
    };

    assert_dataframe_preserved(&returned, &df);
    let Some(content) = read_file_or_return(&output_path, "csv export file should be readable")
    else {
        return;
    };
    assert_eq!(content.lines().next(), Some("name,age"));
    assert!(content.contains(&format!("alice,{EXPORT_ALICE_AGE}")));
    assert!(content.contains(&format!("bob,{EXPORT_BOB_AGE}")));
}

#[test]
fn export_excel_writes_xlsx_file_and_preserves_dataframe() {
    let Some(temp) = relative_temp_dir_or_return(RelativeTempDir {
        prefix: "row-ops-xlsx-",
        context: "temp dir should build for xlsx export test",
    }) else {
        return;
    };
    let Some(output_path) = relative_output_path_or_return(
        &temp,
        RelativeOutputPath {
            filename: "out.xlsx",
            context: "xlsx export path should be relative",
        },
    ) else {
        return;
    };
    let Some(df) = data_frame_or_return(
        df!("name" => ["alice", "bob"], "age" => [EXPORT_ALICE_AGE, EXPORT_BOB_AGE]),
        "xlsx export fixture",
    ) else {
        return;
    };
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(export_params(&output_path, "excel")),
    });

    let Some(returned) = export_result_or_return(df.clone(), &t, "excel export should succeed")
    else {
        return;
    };

    assert_dataframe_preserved(&returned, &df);
    let Some(rows) = read_xlsx_rows_or_return(&output_path, "xlsx export should read back") else {
        return;
    };
    assert!(rows.iter().flatten().any(|cell| cell == "name"));
    assert!(rows.iter().flatten().any(|cell| cell == "alice"));
    assert!(
        rows.iter()
            .flatten()
            .any(|cell| cell == &EXPORT_BOB_AGE.to_string())
    );
}

#[test]
fn export_parquet_writes_readable_file_and_preserves_dataframe() {
    let Some(temp) = relative_temp_dir_or_return(RelativeTempDir {
        prefix: "row-ops-parquet-",
        context: "temp dir should build for parquet export test",
    }) else {
        return;
    };
    let Some(output_path) = relative_output_path_or_return(
        &temp,
        RelativeOutputPath {
            filename: "out.parquet",
            context: "parquet export path should be relative",
        },
    ) else {
        return;
    };
    let Some(df) = data_frame_or_return(
        df!("name" => ["alice", "bob"], "age" => [EXPORT_ALICE_AGE, EXPORT_BOB_AGE]),
        "parquet export fixture",
    ) else {
        return;
    };
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(export_params(&output_path, "parquet")),
    });

    let Some(returned) = export_result_or_return(df.clone(), &t, "parquet export should succeed")
    else {
        return;
    };

    assert_dataframe_preserved(&returned, &df);
    let Some(readback) = read_parquet_or_return(&output_path, "parquet export should read back")
    else {
        return;
    };
    assert_dataframe_preserved(&readback, &df);
}

#[test]
fn export_unsupported_format_has_no_side_effect() {
    let Some(temp) = relative_temp_dir_or_return(RelativeTempDir {
        prefix: "row-ops-unsupported-export-",
        context: "temp dir should build for unsupported export test",
    }) else {
        return;
    };
    let Some(output_path) = relative_output_path_or_return(
        &temp,
        RelativeOutputPath {
            filename: "out.xml",
            context: "unsupported export path should be relative",
        },
    ) else {
        return;
    };
    let Some(df) = data_frame_or_return(df!("name" => ["alice"]), "unsupported export fixture")
    else {
        return;
    };
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(export_params(&output_path, "xml")),
    });

    let result = apply_export_transformation(df, &t);

    assert!(result.is_err(), "unsupported export format should fail");
    assert!(!output_path.exists());
}

#[test]
fn export_oversize_payload_has_no_side_effect() {
    let Some(temp) = relative_temp_dir_or_return(RelativeTempDir {
        prefix: "row-ops-oversize-export-",
        context: "temp dir should build for oversize export test",
    }) else {
        return;
    };
    let Some(output_path) = relative_output_path_or_return(
        &temp,
        RelativeOutputPath {
            filename: "out.csv",
            context: "oversize export path should be relative",
        },
    ) else {
        return;
    };
    let Some(df) = data_frame_or_return(df!("name" => ["alice", "bob"]), "oversize fixture") else {
        return;
    };
    let mut params = export_params(&output_path, "csv");
    params.insert("max_rows".to_string(), "1".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    let result = apply_export_transformation(df, &t);

    assert!(result.is_err(), "oversize export should fail");
    assert!(!output_path.exists());
}

#[test]
fn export_invalid_schema_preserves_existing_file_even_with_overwrite_true() {
    let Some(temp) = relative_temp_dir_or_return(RelativeTempDir {
        prefix: "row-ops-invalid-schema-export-",
        context: "temp dir should build for invalid schema export test",
    }) else {
        return;
    };
    let Some(output_path) = relative_output_path_or_return(
        &temp,
        RelativeOutputPath {
            filename: "out.csv",
            context: "invalid schema export path should be relative",
        },
    ) else {
        return;
    };
    let Some(()) = write_file_or_return(
        &output_path,
        FileWrite {
            contents: "sentinel",
            context: "sentinel should seed invalid schema test",
        },
    ) else {
        return;
    };
    let Some(df) = data_frame_or_return(df!("" => [1i32]), "invalid schema fixture") else {
        return;
    };
    let mut params = export_params(&output_path, "csv");
    params.insert("overwrite".to_string(), "true".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    let result = apply_export_transformation(df, &t);

    assert!(
        result.is_err(),
        "invalid schema export should fail before overwrite"
    );
    let Some(content) = read_file_or_return(&output_path, "sentinel should be preserved") else {
        return;
    };
    assert_eq!(content, "sentinel");
}

#[test]
fn export_output_path_diagnostics_redact_absolute_path() {
    let Some(df) = data_frame_or_return(df!("name" => ["alice"]), "redaction fixture") else {
        return;
    };
    let secret_absolute_path = "/tmp/seaglass-secret-export-token/out.csv";
    let mut params = HashMap::new();
    params.insert("output_path".to_string(), secret_absolute_path.to_string());
    params.insert("format".to_string(), "csv".to_string());
    params.insert("csv_delimiter".to_string(), "comma".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    let result = apply_export_transformation(df, &t);

    assert!(result.is_err(), "unsafe absolute path should fail");
    let Err(error) = result else {
        return;
    };
    let diagnostic = error.to_string();
    assert!(diagnostic.contains("output_path authority"));
    assert!(!diagnostic.contains(secret_absolute_path));
    assert!(!diagnostic.contains("secret-export-token"));
}

#[test]
fn lazy_export_handle_reuses_hardened_policy_for_missing_csv_delimiter() {
    let Some(df) = data_frame_or_return(df!("name" => ["alice"]), "lazy export fixture") else {
        return;
    };
    let mut params = HashMap::new();
    params.insert(
        "output_path".to_string(),
        "target/tmp/lazy-missing-delimiter.csv".to_string(),
    );
    params.insert("format".to_string(), "csv".to_string());
    let t = transformation(TransformDef {
        type_name: "Export",
        column: "",
        params: Some(params),
    });

    let result = ExportOperations::new().handle_export(&df, &t);

    assert!(
        result.is_err(),
        "lazy export should reuse eager CSV delimiter gate"
    );
    let Err(error) = result else {
        return;
    };
    assert!(error.to_string().contains("CSV delimiter"));
}

#[test]
fn export_sink_policy_rejects_invalid_schema_without_io() {
    let Some(config) = export_config_or_return(
        &transformation(TransformDef {
            type_name: "Export",
            column: "",
            params: Some(export_params(
                Path::new("target/tmp/invalid-schema.csv"),
                "csv",
            )),
        }),
        "export config should build for invalid schema policy test",
    ) else {
        return;
    };
    let Some(df) = data_frame_or_return(df!("" => [1i32]), "invalid schema policy fixture") else {
        return;
    };

    let result = validate_export_sink_policy(&config, &df);

    assert!(result.is_err(), "invalid schema should fail in pure policy");
}
