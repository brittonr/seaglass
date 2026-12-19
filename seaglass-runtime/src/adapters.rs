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

    /// Convert a Polars `DataFrame` to XML through the engine data-format adapter.
    pub fn dataframe_to_xml(
        df: &mut ::polars::prelude::DataFrame,
    ) -> Result<String, crate::RuntimeError> {
        seaglass_pipeline::executor::data_format::dataframe_to_xml(df).map_err(|error| {
            crate::RuntimeError::ExecutionFailed {
                backend: crate::RuntimeBackend::Polars,
                reason: error.to_string(),
            }
        })
    }

    /// Convert a Polars `DataFrame` to a backend-neutral runtime table through the runtime adapter.
    pub fn data_frame_to_runtime_table(
        data_frame: &::polars::prelude::DataFrame,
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
    ) -> Result<::polars::prelude::DataFrame, crate::RuntimeError> {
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

    impl RuntimeTableOutputAdapterError {
        #[cfg_attr(
            any(dylint, dylint_lib = "tigerstyle"),
            allow(
                tigerstyle::fragile_exhaustive_enum_match,
                tigerstyle::missing_const_fn,
                reason = "every output adapter error variant maps 1:1 to a RuntimeOutputError variant and owns String fields that cannot drop in const fn"
            )
        )]
        pub(crate) fn into_output_error(self) -> crate::export::RuntimeOutputError {
            match self {
                Self::InvalidPlan(error) => {
                    crate::export::RuntimeOutputError::InvalidExportPlan(error)
                }
                Self::TableAdapter { reason } => {
                    crate::export::RuntimeOutputError::TableAdapter { reason }
                }
                Self::OutputWrite { reason } => {
                    crate::export::RuntimeOutputError::OutputWrite { reason }
                }
            }
        }
    }

    impl core::fmt::Display for RuntimeTableOutputAdapterError {
        #[cfg_attr(
            any(dylint, dylint_lib = "tigerstyle"),
            allow(
                tigerstyle::missing_const_fn,
                reason = "stable Rust does not support const trait implementation methods"
            )
        )]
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
    ) -> Result<
        seaglass_platform_core::download::payload::Exported<()>,
        RuntimeTableOutputAdapterError,
    > {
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

    const fn invalid_plan_error(
        error: crate::ports::RuntimePortError,
    ) -> RuntimeTableOutputAdapterError {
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
    ) -> Result<Option<::polars::prelude::DataFrame>, crate::RuntimeError> {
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
    mod tests;
}
