//! Adapter conversions from provider-owned facts to DataFrame and Pipeline values.

mod pipeline;
mod validation;

pub use validation::{
    validate_customer_sample_columns, validate_empty_sample_columns, validate_small_sample_columns,
    validate_true_e2e_demo_columns,
};

pub fn try_create_sample_pipeline_with_columns(
    columns: crate::facts::CustomerSampleColumns,
    validations: Vec<seaglass_types::pipeline::validation_item::Validation>,
) -> SampleDataProviderResult<seaglass_types::pipeline::Pipeline> {
    pipeline::try_create_sample_with_columns(columns, validations)
}

pub fn try_create_true_e2e_demo_pipeline_with_columns(
    columns: crate::facts::TrueE2eDemoColumns,
    validations: Vec<seaglass_types::pipeline::validation_item::Validation>,
) -> SampleDataProviderResult<seaglass_types::pipeline::Pipeline> {
    pipeline::try_create_true_e2e_demo_with_columns(columns, validations)
}

const CUSTOMER_DATAFRAME_CONTEXT: &str = "customer sample DataFrame adapter";
const SMALL_DATAFRAME_CONTEXT: &str = "small sample DataFrame adapter";
const EMPTY_DATAFRAME_CONTEXT: &str = "empty sample DataFrame adapter";
const TRUE_E2E_DEMO_DATAFRAME_CONTEXT: &str = "true E2E demo DataFrame adapter";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SamplePipelineBuildResult {
    pub sample_data_failed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SampleDataProviderError {
    InvalidFacts {
        owner: &'static str,
        field: &'static str,
        expected_len: usize,
        actual_len: usize,
    },
    DataFrameAdapter {
        context: &'static str,
        reason: String,
    },
}

impl core::fmt::Display for SampleDataProviderError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the Display trait contract cannot declare this formatter method const"
        )
    )]
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidFacts {
                owner,
                field,
                expected_len,
                actual_len,
            } => write!(
                formatter,
                "invalid {owner}: field {field} has length {actual_len}, expected {expected_len}"
            ),
            Self::DataFrameAdapter { context, reason } => {
                write!(formatter, "{context} failed: {reason}")
            }
        }
    }
}

impl std::error::Error for SampleDataProviderError {}

pub type SampleDataProviderResult<T> = Result<T, SampleDataProviderError>;

#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
pub fn create_sample_dataset(
) -> SampleDataProviderResult<seaglass_dataframe_model::shared_df::SharedDataFrame> {
    customer_sample_dataframe_from_columns(crate::facts::customer_sample_columns())
}

#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
pub fn create_small_sample_dataset(
) -> SampleDataProviderResult<seaglass_dataframe_model::shared_df::SharedDataFrame> {
    small_sample_dataframe_from_columns(crate::facts::small_sample_columns())
}

#[cfg(any(test, feature = "sample-data", debug_assertions))]
pub fn create_empty_dataset(
) -> SampleDataProviderResult<seaglass_dataframe_model::shared_df::SharedDataFrame> {
    empty_sample_dataframe_from_columns(crate::facts::empty_sample_columns())
}

#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
pub fn create_sample_pipeline() -> (
    seaglass_types::pipeline::Pipeline,
    SamplePipelineBuildResult,
) {
    create_sample_pipeline_with_validations(crate::build_sample_validations())
}

#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
pub fn create_sample_pipeline_with_validations(
    validations: Vec<seaglass_types::pipeline::validation_item::Validation>,
) -> (
    seaglass_types::pipeline::Pipeline,
    SamplePipelineBuildResult,
) {
    match try_create_sample_pipeline_with_columns(
        crate::facts::customer_sample_columns(),
        validations,
    ) {
        Ok(pipeline) => (pipeline, SamplePipelineBuildResult::default()),
        Err(_) => (
            seaglass_types::pipeline::Pipeline::new(),
            SamplePipelineBuildResult {
                sample_data_failed: true,
            },
        ),
    }
}

#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
pub fn create_true_e2e_demo_pipeline() -> (
    seaglass_types::pipeline::Pipeline,
    SamplePipelineBuildResult,
) {
    let validations: Vec<seaglass_types::pipeline::validation_item::Validation> =
        crate::facts::true_e2e_demo_validations()
            .iter()
            .map(crate::schema::validation_from_fact)
            .collect();
    match try_create_true_e2e_demo_pipeline_with_columns(
        crate::facts::true_e2e_demo_columns(),
        validations,
    ) {
        Ok(pipeline) => (pipeline, SamplePipelineBuildResult::default()),
        Err(_) => (
            seaglass_types::pipeline::Pipeline::new(),
            SamplePipelineBuildResult {
                sample_data_failed: true,
            },
        ),
    }
}

pub fn customer_sample_dataframe_from_columns(
    columns: crate::facts::CustomerSampleColumns,
) -> SampleDataProviderResult<seaglass_dataframe_model::shared_df::SharedDataFrame> {
    validate_customer_sample_columns(&columns)?;
    let dataframe = polars::df! {
        crate::facts::CUSTOMER_ID_COLUMN => columns.customer_ids,
        crate::facts::NAME_COLUMN => columns.names,
        crate::facts::AGE_COLUMN => columns.ages,
        crate::facts::CITY_COLUMN => columns.cities,
        crate::facts::SALARY_COLUMN => columns.salaries,
        crate::facts::DEPARTMENT_COLUMN => columns.departments,
        crate::facts::START_DATE_COLUMN => columns.start_dates,
        crate::facts::IS_ACTIVE_COLUMN => columns.active_flags,
    }
    .map_err(|error| dataframe_error(CUSTOMER_DATAFRAME_CONTEXT, error))?;

    Ok(wrap_shared_dataframe(dataframe))
}

pub fn small_sample_dataframe_from_columns(
    columns: crate::facts::SmallSampleColumns,
) -> SampleDataProviderResult<seaglass_dataframe_model::shared_df::SharedDataFrame> {
    validate_small_sample_columns(&columns)?;
    let dataframe = polars::df! {
        seaglass_constants::data_constants::COL_ID => columns.ids,
        seaglass_constants::data_constants::COL_NAME => columns.names,
        crate::facts::SCORE_COLUMN => columns.scores,
        crate::facts::GRADE_COLUMN => columns.grades,
        crate::facts::PASSED_COLUMN => columns.passed,
    }
    .map_err(|error| dataframe_error(SMALL_DATAFRAME_CONTEXT, error))?;

    Ok(wrap_shared_dataframe(dataframe))
}

pub fn empty_sample_dataframe_from_columns(
    columns: crate::facts::EmptySampleColumns,
) -> SampleDataProviderResult<seaglass_dataframe_model::shared_df::SharedDataFrame> {
    validate_empty_sample_columns(&columns)?;
    let dataframe = polars::df! {
        crate::facts::EMPTY_COLUMN_1 => columns.text_values,
        crate::facts::EMPTY_COLUMN_2 => columns.integer_values,
        crate::facts::EMPTY_COLUMN_3 => columns.decimal_values,
    }
    .map_err(|error| dataframe_error(EMPTY_DATAFRAME_CONTEXT, error))?;

    Ok(wrap_shared_dataframe(dataframe))
}

pub fn true_e2e_demo_dataframe_from_columns(
    columns: crate::facts::TrueE2eDemoColumns,
) -> SampleDataProviderResult<seaglass_dataframe_model::shared_df::SharedDataFrame> {
    validate_true_e2e_demo_columns(&columns)?;
    let dataframe = polars::df! {
        crate::facts::CUSTOMER_ID_COLUMN => columns.customer_ids,
        crate::facts::NAME_COLUMN => columns.names,
        crate::facts::EMAIL_COLUMN => columns.emails,
        crate::facts::STATUS_COLUMN => columns.statuses,
        crate::facts::REGION_COLUMN => columns.regions,
        crate::facts::NOTES_COLUMN => columns.notes,
    }
    .map_err(|error| dataframe_error(TRUE_E2E_DEMO_DATAFRAME_CONTEXT, error))?;
    debug_assert_eq!(dataframe.height(), crate::facts::TRUE_E2E_DEMO_ROW_COUNT);
    debug_assert_eq!(dataframe.width(), crate::facts::TRUE_E2E_DEMO_COLUMN_COUNT);

    Ok(wrap_shared_dataframe(dataframe))
}

fn dataframe_error(
    context: &'static str,
    error: polars::prelude::PolarsError,
) -> SampleDataProviderError {
    SampleDataProviderError::DataFrameAdapter {
        context,
        reason: error.to_string(),
    }
}

fn wrap_shared_dataframe(
    dataframe: polars::prelude::DataFrame,
) -> seaglass_dataframe_model::shared_df::SharedDataFrame {
    #[cfg(target_arch = "wasm32")]
    {
        std::rc::Rc::new(dataframe)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::sync::Arc::new(dataframe)
    }
}
