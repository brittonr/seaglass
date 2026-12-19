//! Executor failures must not quote cells from credential columns.

use polars::prelude::{Column, DataFrame, DataType, NamedFrom, Series};
use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
use seaglass_pipeline::executor::{ExecutionOptions, ExecutorError, execute_pipeline_with_options};
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::{Node, Pipeline, Transformation};

const SECRET_CELLS: [&str; 2] = ["hunter2-SECRET", "swordfish-SECRET"];

fn assert_no_secret(message: &str) {
    for secret in SECRET_CELLS {
        assert!(!message.contains(secret), "{message}");
    }
}

/// Run `ToDate` over `column` of a frame whose cells are not dates.
fn failed_date_conversion(column: &str) -> String {
    let mut pipeline = Pipeline::new();
    pipeline.original_df = DataFrame::new(
        SECRET_CELLS.len(),
        vec![
            Column::new("password".into(), &SECRET_CELLS),
            Column::new("nickname".into(), &SECRET_CELLS),
        ],
    )
    .expect("fixture dataframe")
    .into_shared();
    pipeline.file_loaded = true;

    let mut node = Node::new("convert".try_into().expect("valid id"), "Convert");
    node.input_source = InputSource::Original;
    let mut conversion = Transformation::new("ToDate", column, "parse as dates");
    conversion.enabled = true;
    node.transformations.push(conversion);
    pipeline.pipeline = vec![node];

    execute_pipeline_with_options(&mut pipeline, None, ExecutionOptions::default())
        .expect_err("text cells are not dates")
        .to_string()
}

#[test]
fn lazy_conversion_failure_masks_cells_of_credential_columns() {
    let message = failed_date_conversion("password");

    assert_no_secret(&message);
    assert!(message.contains("failed in column 'password'"), "{message}");
    assert!(message.contains("[REDACTED]"), "{message}");
}

#[test]
fn lazy_conversion_failure_keeps_cells_of_ordinary_columns() {
    let message = failed_date_conversion("nickname");

    assert!(
        SECRET_CELLS.iter().any(|cell| message.contains(cell)),
        "{message}"
    );
    assert!(!message.contains("[REDACTED]"), "{message}");
}

#[test]
fn every_text_carrying_variant_masks_polars_cast_failures() {
    let error = Series::new("api_key".into(), SECRET_CELLS)
        .strict_cast(&DataType::Int64)
        .expect_err("text cells are not integers");
    let text = error.to_string();
    assert!(
        text.contains(SECRET_CELLS[0]),
        "premise: Polars quotes the failing cells: {text}"
    );

    for wrapped in [
        ExecutorError::Polars(error),
        ExecutorError::TransformationFailed(text.clone()),
        ExecutorError::DataLoading(text.clone()),
        ExecutorError::DataAccess(text.clone()),
        ExecutorError::ValidationFailed(text.clone()),
        ExecutorError::PipelineExecution(text),
    ] {
        let message = wrapped.to_string();
        assert_no_secret(&message);
        assert!(message.contains("failed in column 'api_key'"), "{message}");
    }
}
