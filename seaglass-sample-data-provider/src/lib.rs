#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Explicit sample-data provider boundary for Seaglass demo fixtures.
//!
//! Pure sample facts live in [`facts`], and bounded deterministic synthetic
//! generation lives in [`synthetic_data`]. Adapter functions in [`adapter`] own
//! DataFrame and pipeline conversion. Compatibility crates should delegate here
//! instead of owning sample/demo behavior inside broad service buckets.

pub mod adapter;
pub mod facts;
pub mod schema;
pub mod synthetic_data;

#[cfg(any(test, feature = "sample-data", debug_assertions))]
pub use adapter::create_empty_dataset;
#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
pub use adapter::{
    create_sample_dataset, create_sample_pipeline, create_sample_pipeline_with_validations,
    create_small_sample_dataset, create_true_e2e_demo_pipeline,
};
pub use adapter::{
    customer_sample_dataframe_from_columns, empty_sample_dataframe_from_columns,
    small_sample_dataframe_from_columns, true_e2e_demo_dataframe_from_columns,
    try_create_sample_pipeline_with_columns, try_create_true_e2e_demo_pipeline_with_columns,
    validate_customer_sample_columns, validate_empty_sample_columns, validate_small_sample_columns,
    validate_true_e2e_demo_columns, SampleDataProviderError, SampleDataProviderResult,
    SamplePipelineBuildResult,
};
pub use facts::{
    customer_sample_columns, empty_sample_columns, small_sample_columns, true_e2e_demo_columns,
    TrueE2eDemoStoryHighlight, TrueE2eDemoValidationCallout, AGE_COLUMN, AGE_RANGE_INDEX,
    CITY_COLUMN, CUSTOMER_ID_COLUMN, CUSTOMER_ID_START, DEPARTMENT_COLUMN, EMAIL_COLUMN,
    FULL_SAMPLE_COLUMN_COUNT, FULL_SAMPLE_ROW_COUNT, GRADE_COLUMN, INVALID_HIGH_AGE,
    INVALID_LOW_AGE, IS_ACTIVE_COLUMN, MAX_SALARY_INDEX, NAMES_FIELD, NAME_COLUMN, NOTES_COLUMN,
    PASSED_COLUMN, REGION_COLUMN, SALARIES_FIELD, SALARY_COLUMN, SALARY_OUTLIER_THRESHOLD,
    SAMPLE_VALIDATION_COUNT, SCORE_COLUMN, SMALL_SAMPLE_COLUMN_COUNT, SMALL_SAMPLE_ROW_COUNT,
    START_DATE_COLUMN, STATUS_COLUMN, TRUE_E2E_DEMO_COLUMN_COUNT, TRUE_E2E_DEMO_DESCRIPTION,
    TRUE_E2E_DEMO_EXPECTED_VALIDATION_ISSUES, TRUE_E2E_DEMO_ROW_COUNT, TRUE_E2E_DEMO_TITLE,
    TRUE_E2E_DEMO_VALIDATION_COUNT,
};
pub use schema::{
    build_hardcoded_validations, build_sample_validations, load_sample_validations_from_path,
    validation_from_fact,
};

pub type TrueE2eDemoStoryFacts = facts::TrueE2eDemoStory;

pub fn true_e2e_demo_story_facts() -> TrueE2eDemoStoryFacts {
    facts::true_e2e_demo_story()
}

pub fn true_e2e_demo_validation_facts() -> Vec<facts::SampleValidationFact> {
    facts::true_e2e_demo_validations()
}

pub fn hardcoded_validation_facts() -> Vec<facts::SampleValidationFact> {
    facts::hardcoded_validations()
}

pub mod provider_owner {
    pub use crate::{adapter::*, facts::*, schema::*};
    pub use crate::{
        hardcoded_validation_facts, true_e2e_demo_story_facts, true_e2e_demo_validation_facts,
        TrueE2eDemoStoryFacts,
    };
}

#[cfg(test)]
mod tests;
