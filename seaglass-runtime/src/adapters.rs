//! Explicit backend adapter modules for runtime consumers that opt into backend-specific types.

pub mod arrow {
    pub use seaglass_pipeline::runtime::RuntimeArrowTable;
}

pub mod polars {
    //! Polars-specific compatibility helpers.
    //!
    //! Default embedding code should prefer `RuntimeTable`-based APIs from the crate root.
    //! These functions intentionally expose Polars `DataFrame` values for legacy callers
    //! that need direct adapter access.

    use ::polars::prelude::DataFrame;

    /// Convert a Polars `DataFrame` to XML through the engine data-format adapter.
    pub fn dataframe_to_xml(df: &mut DataFrame) -> Result<String, crate::RuntimeError> {
        seaglass_pipeline::executor::data_format::dataframe_to_xml(df).map_err(|error| {
            crate::RuntimeError::ExecutionFailed {
                backend: crate::RuntimeBackend::Polars,
                reason: error.to_string(),
            }
        })
    }

    /// Convert a Polars `DataFrame` to a backend-neutral runtime table through the runtime adapter.
    pub fn data_frame_to_runtime_table(
        data_frame: &DataFrame,
    ) -> Result<crate::RuntimeTable, crate::RuntimeError> {
        seaglass_pipeline::backend::polars::data_frame_to_runtime_table(data_frame).map_err(
            |error| crate::RuntimeError::ExecutionFailed {
                backend: crate::RuntimeBackend::Polars,
                reason: error.to_string(),
            },
        )
    }

    /// Convert a backend-neutral runtime table to a Polars `DataFrame` through the runtime adapter.
    pub fn runtime_table_to_data_frame(
        table: crate::RuntimeTable,
    ) -> Result<DataFrame, crate::RuntimeError> {
        seaglass_pipeline::backend::polars::runtime_table_to_data_frame(table).map_err(|error| {
            crate::RuntimeError::ExecutionFailed {
                backend: crate::RuntimeBackend::Polars,
                reason: error.to_string(),
            }
        })
    }

    /// Structured failures from the Polars runtime-table output adapter.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RuntimeTableOutputAdapterError {
        /// Backend-neutral export plan no longer matches the table at the adapter boundary.
        InvalidPlan(crate::ports::RuntimePortError),
        /// Runtime table could not be converted into the Polars backend payload.
        TableAdapter { reason: String },
        /// Pipeline output writer rejected the backend payload or sink.
        OutputWrite { reason: String },
    }

    impl core::fmt::Display for RuntimeTableOutputAdapterError {
        fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            match self {
                Self::InvalidPlan(error) => {
                    write!(formatter, "runtime table export plan failed: {error}")
                }
                Self::TableAdapter { reason } => {
                    write!(formatter, "runtime table Polars adapter failed: {reason}")
                }
                Self::OutputWrite { reason } => {
                    write!(formatter, "runtime table output write failed: {reason}")
                }
            }
        }
    }

    impl std::error::Error for RuntimeTableOutputAdapterError {}

    /// Imperative shell: materialize a planned runtime-table export through the Polars adapter.
    pub fn save_runtime_table_output_with_plan(
        table: &crate::RuntimeTable,
        pipeline: &seaglass_types::pipeline::Pipeline,
        plan: &crate::ports::RuntimeTableExportPlan,
    ) -> Result<(), RuntimeTableOutputAdapterError> {
        crate::ports::validate_export_plan_matches_table(plan, table)
            .map_err(invalid_plan_error)?;

        let mut data_frame =
            runtime_table_to_data_frame(table.clone()).map_err(table_adapter_error)?;
        seaglass_pipeline::executor::save_output(&mut data_frame, pipeline).map_err(|error| {
            RuntimeTableOutputAdapterError::OutputWrite {
                reason: error.to_string(),
            }
        })
    }

    fn invalid_plan_error(error: crate::ports::RuntimePortError) -> RuntimeTableOutputAdapterError {
        RuntimeTableOutputAdapterError::InvalidPlan(error)
    }

    fn table_adapter_error(error: crate::RuntimeError) -> RuntimeTableOutputAdapterError {
        RuntimeTableOutputAdapterError::TableAdapter {
            reason: error.to_string(),
        }
    }

    /// Reapply one legacy mutable-pipeline node through the Polars executor adapter.
    pub fn reapply_node_transformations_at(
        pipeline: &mut seaglass_types::pipeline::Pipeline,
        node_n: u32,
        now_utc: chrono::DateTime<chrono::Utc>,
    ) -> Result<Option<DataFrame>, crate::RuntimeError> {
        let node_ix =
            usize::try_from(node_n).map_err(|_| crate::RuntimeError::ExecutionFailed {
                backend: crate::RuntimeBackend::Polars,
                reason: format!("node index {node_n} does not fit platform usize"),
            })?;

        seaglass_pipeline::executor::reapply_node_transformations_at(pipeline, node_ix, now_utc)
            .map_err(|error| crate::RuntimeError::ExecutionFailed {
                backend: crate::RuntimeBackend::Polars,
                reason: error.to_string(),
            })
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use chrono::TimeZone;
        use seaglass_types::parsed::TransformationType;
        use seaglass_types::pipeline::{Node, Pipeline, Transformation};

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
        fn polars_adapter_converts_dataframe_to_xml() {
            let mut df =
                ::polars::df!(XML_COLUMN => [XML_VALUE]).expect("test DataFrame should build");

            let xml = dataframe_to_xml(&mut df).expect("XML conversion should succeed");

            assert!(
                xml.contains(XML_COLUMN),
                "XML should include the column name"
            );
            assert!(xml.contains(XML_VALUE), "XML should include the cell value");
        }

        #[test]
        fn polars_adapter_roundtrips_dataframe_through_runtime_table() {
            let data_frame =
                ::polars::df!(DATA_COLUMN => [INPUT_VALUE]).expect("test DataFrame should build");

            let table = data_frame_to_runtime_table(&data_frame)
                .expect("DataFrame should convert to runtime table");
            let roundtrip = runtime_table_to_data_frame(table)
                .expect("runtime table should convert back to DataFrame");

            assert_eq!(roundtrip.height(), data_frame.height());
            assert_eq!(roundtrip.width(), data_frame.width());
            assert!(roundtrip.column(DATA_COLUMN).is_ok());
        }

        #[test]
        fn polars_adapter_rejects_empty_dataframe_column_name() {
            let data_frame =
                ::polars::df!(EMPTY_COLUMN => [INPUT_VALUE]).expect("test DataFrame should build");

            let error = data_frame_to_runtime_table(&data_frame)
                .expect_err("empty column name should fail closed");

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
        fn polars_adapter_rejects_stale_export_plan_before_conversion() {
            let table = runtime_output_table();
            let plan = crate::ports::RuntimeTableExportPlan {
                row_count: u64::from(table.row_count()),
                column_count: table.column_count(),
                column_names: vec![MISMATCHED_PLAN_COLUMN.to_string()],
            };
            let pipeline = Pipeline::new();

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
        fn polars_adapter_reports_executor_errors_without_dataframe_leak() {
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

        fn pipeline_with_unknown_transformation() -> Pipeline {
            let input_df =
                ::polars::df!(DATA_COLUMN => [INPUT_VALUE]).expect("test DataFrame should build");
            let mut node = Node::new(CUSTOM_NODE_ID, CUSTOM_NODE_LABEL);
            node.transformations.push(Transformation {
                type_name: TransformationType::Custom(UNKNOWN_TRANSFORMATION.to_string()),
                column: DATA_COLUMN.to_string(),
                enabled: true,
                ..Transformation::default()
            });

            let mut pipeline = Pipeline::new();
            pipeline.original_df = std::sync::Arc::new(input_df);
            pipeline.file_loaded = true;
            pipeline.pipeline.push(node);
            debug_assert_eq!(pipeline.pipeline.len(), EXPECTED_NODE_COUNT);
            pipeline
        }
    }
}
