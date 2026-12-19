use super::*;
use chrono::TimeZone;

const XML_COLUMN: &str = "name";
const XML_VALUE: &str = "ALICE";
const DATA_COLUMN: &str = "value";
const EMPTY_COLUMN: &str = "";
const MISMATCHED_PLAN_COLUMN: &str = "mismatched";
const INPUT_VALUE: i64 = 7;
const CUSTOM_NODE_ID: &str = "custom_node";
const CUSTOM_NODE_LABEL: &str = "Custom Node";
const UNKNOWN_TRANSFORMATION: &str = "MissingAdapterTransform";
const NODE_INDEX: u32 = 0;
const EXPECTED_NODE_COUNT: usize = 1;
const FIXED_YEAR: i32 = 2026;
const FIXED_MONTH: u32 = 1;
const FIXED_DAY: u32 = 2;
const FIXED_HOUR: u32 = 3;
const FIXED_MINUTE: u32 = 4;
const FIXED_SECOND: u32 = 5;

#[test]
fn adapter_converts_dataframe_to_xml() {
    let mut df = ::polars::df!(XML_COLUMN => [XML_VALUE]).expect("test DataFrame should build");

    let xml = dataframe_to_xml(&mut df).expect("XML conversion should succeed");

    assert!(
        xml.contains(XML_COLUMN),
        "XML should include the column name"
    );
    assert!(xml.contains(XML_VALUE), "XML should include the cell value");
}

#[test]
fn adapter_roundtrips_dataframe_through_runtime_table() {
    let data_frame =
        ::polars::df!(DATA_COLUMN => [INPUT_VALUE]).expect("test DataFrame should build");

    let table = data_frame_to_runtime_table(&data_frame)
        .expect("DataFrame should convert to runtime table");
    let roundtrip =
        runtime_table_to_data_frame(table).expect("runtime table should convert back to DataFrame");

    assert_eq!(roundtrip.height(), data_frame.height());
    assert_eq!(roundtrip.width(), data_frame.width());
    assert!(roundtrip.column(DATA_COLUMN).is_ok());
}

#[test]
fn adapter_rejects_empty_dataframe_column_name() {
    let data_frame =
        ::polars::df!(EMPTY_COLUMN => [INPUT_VALUE]).expect("test DataFrame should build");

    let error =
        data_frame_to_runtime_table(&data_frame).expect_err("empty column name should fail closed");

    match error {
        crate::RuntimeError::ExecutionFailed { backend, reason } => {
            assert_eq!(backend, crate::RuntimeBackend::Polars);
            assert!(
                reason.contains("column name"),
                "adapter error should describe column-name failure: {reason}"
            );
        }
        other => panic!("expected ExecutionFailed adapter error, got {other:?}"),
    }
}

#[test]
fn adapter_rejects_stale_export_plan_before_conversion() {
    let table = runtime_output_table();
    let plan = crate::ports::RuntimeTableExportPlan {
        row_count: u64::from(table.row_count()),
        column_count: table.column_count(),
        column_names: vec![MISMATCHED_PLAN_COLUMN.to_string()],
    };
    let pipeline = seaglass_types::pipeline::Pipeline::new();

    let error = save_runtime_table_output_with_plan(&table, &pipeline, &plan)
        .expect_err("stale export plan should fail before adapter conversion");

    match error {
        RuntimeTableOutputAdapterError::InvalidPlan(
            crate::ports::RuntimePortError::PlanTableMismatch { field, .. },
        ) => {
            assert_eq!(field, "column_names");
        }
        other => panic!("expected InvalidPlan adapter error, got {other:?}"),
    }
}

#[test]
fn adapter_reports_executor_errors_without_dataframe_leak() {
    let mut pipeline = pipeline_with_unknown_transformation();

    let error = reapply_node_transformations_at(&mut pipeline, NODE_INDEX, fixed_time())
        .expect_err("unknown transformation should fail through RuntimeError");

    match error {
        crate::RuntimeError::ExecutionFailed { backend, reason } => {
            assert_eq!(backend, crate::RuntimeBackend::Polars);
            assert!(
                !reason.is_empty(),
                "adapter error reason should be populated"
            );
            assert!(
                !reason.contains("DataFrame"),
                "adapter error should avoid leaking DataFrame internals: {reason}"
            );
        }
        other => panic!("expected ExecutionFailed adapter error, got {other:?}"),
    }
}

fn fixed_time() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc
        .with_ymd_and_hms(
            FIXED_YEAR,
            FIXED_MONTH,
            FIXED_DAY,
            FIXED_HOUR,
            FIXED_MINUTE,
            FIXED_SECOND,
        )
        .single()
        .expect("fixed timestamp should be valid")
}

fn runtime_output_table() -> crate::RuntimeTable {
    crate::RuntimeTable::new(vec![crate::RuntimeColumn::integers(
        DATA_COLUMN,
        [INPUT_VALUE],
    )
    .expect("runtime adapter test column should build")])
    .expect("runtime adapter test table should build")
}

fn pipeline_with_unknown_transformation() -> seaglass_types::pipeline::Pipeline {
    let input_df =
        ::polars::df!(DATA_COLUMN => [INPUT_VALUE]).expect("test DataFrame should build");
    let mut node = seaglass_types::pipeline::Node::new(
        (CUSTOM_NODE_ID).try_into().expect("valid fixture ID"),
        CUSTOM_NODE_LABEL,
    );
    node.transformations
        .push(seaglass_types::pipeline::Transformation {
            type_name: seaglass_types::parsed::TransformationType::Custom(
                UNKNOWN_TRANSFORMATION.to_string(),
            ),
            column: DATA_COLUMN.to_string(),
            enabled: true,
            ..seaglass_types::pipeline::Transformation::default()
        });

    let mut pipeline = seaglass_types::pipeline::Pipeline::new();
    pipeline.original_df = std::sync::Arc::new(input_df);
    pipeline.file_loaded = true;
    pipeline.pipeline.push(node);
    debug_assert_eq!(pipeline.pipeline.len(), EXPECTED_NODE_COUNT);
    pipeline
}
