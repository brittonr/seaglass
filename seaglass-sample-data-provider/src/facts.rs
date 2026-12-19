//! Pure sample facts for demo/customer fixtures.
//!
//! This module owns deterministic row, validation, and demo-story facts only.
//! DataFrame, pipeline, Nickel loading, and compatibility wrappers live outside this core.

pub const CUSTOMER_ID_COLUMN: &str = "customer_id";
pub const NAME_COLUMN: &str = "name";
pub const AGE_COLUMN: &str = "age";
pub const CITY_COLUMN: &str = "city";
pub const SALARY_COLUMN: &str = "salary";
pub const DEPARTMENT_COLUMN: &str = "department";
pub const START_DATE_COLUMN: &str = "start_date";
pub const IS_ACTIVE_COLUMN: &str = "is_active";
pub const SCORE_COLUMN: &str = "score";
pub const GRADE_COLUMN: &str = "grade";
pub const PASSED_COLUMN: &str = "passed";
pub const EMPTY_COLUMN_1: &str = "column_1";
pub const EMPTY_COLUMN_2: &str = "column_2";
pub const EMPTY_COLUMN_3: &str = "column_3";
pub const EMAIL_COLUMN: &str = "email";
pub const STATUS_COLUMN: &str = "status";
pub const REGION_COLUMN: &str = "region";
pub const NOTES_COLUMN: &str = "notes";

pub const CUSTOMER_IDS_FIELD: &str = "customer_ids";
pub const NAMES_FIELD: &str = "names";
pub const AGES_FIELD: &str = "ages";
pub const CITIES_FIELD: &str = "cities";
pub const SALARIES_FIELD: &str = "salaries";
pub const DEPARTMENTS_FIELD: &str = "departments";
pub const START_DATES_FIELD: &str = "start_dates";
pub const ACTIVE_FLAGS_FIELD: &str = "active_flags";
pub const IDS_FIELD: &str = "ids";
pub const SCORES_FIELD: &str = "scores";
pub const GRADES_FIELD: &str = "grades";
pub const PASSED_FIELD: &str = "passed";
pub const EMAILS_FIELD: &str = "emails";
pub const STATUSES_FIELD: &str = "statuses";
pub const REGIONS_FIELD: &str = "regions";
pub const NOTES_FIELD: &str = "notes";

pub const FULL_SAMPLE_ROW_COUNT: usize = 50;
pub const FULL_SAMPLE_COLUMN_COUNT: usize = 8;
pub const FULL_SAMPLE_ROW_COUNT_I32: i32 = 50;
pub const CUSTOMER_ID_START: i32 = 1001;
pub const CUSTOMER_ID_END_EXCLUSIVE: i32 = CUSTOMER_ID_START + FULL_SAMPLE_ROW_COUNT_I32;
pub const INVALID_LOW_AGE: i32 = -5;
pub const INVALID_HIGH_AGE: i32 = 150;
pub const INVALID_NEGATIVE_SALARY: f64 = -5000.0;
pub const INVALID_HIGH_SALARY: f64 = 250000.0;
pub const SALARY_OUTLIER_THRESHOLD: f64 = 200000.0;
pub const DEPARTMENT_COUNT: usize = 5;
pub const SMALL_SAMPLE_ROW_COUNT: usize = 5;
pub const SMALL_SAMPLE_COLUMN_COUNT: usize = 5;
pub const EMPTY_SAMPLE_ROW_COUNT: usize = 0;
pub const EMPTY_SAMPLE_COLUMN_COUNT: usize = 3;
pub const SAMPLE_VALIDATION_COUNT: usize = 7;
pub const TRUE_E2E_DEMO_TITLE: &str = "True E2E Demo Readiness";
pub const TRUE_E2E_DEMO_DESCRIPTION: &str =
    "Local true E2E fixture: clean customer records, validate, export, and reload";
pub const TRUE_E2E_DEMO_ROW_COUNT: usize = 3;
pub const TRUE_E2E_DEMO_COLUMN_COUNT: usize = 6;
pub const TRUE_E2E_DEMO_EXPECTED_VALIDATION_ISSUES: usize = 1;
pub const TRUE_E2E_DEMO_VALIDATION_COUNT: usize = 1;
pub const AGE_RANGE_INDEX: u32 = 0;
pub const SALARY_VALIDATION_INDEX: u32 = 1;
pub const DEPARTMENT_CHECK_INDEX: u32 = 2;
pub const START_DATE_CHECK_INDEX: u32 = 3;
pub const DEPARTMENT_SIZE_CHECK_INDEX: u32 = 4;
pub const AVERAGE_SALARY_INDEX: u32 = 5;
pub const MAX_SALARY_INDEX: u32 = 6;
pub const TRUE_E2E_DEMO_STATUS_ACTIVE_INDEX: u32 = 0;

mod builders;
mod customer;
mod demo;

pub use builders::{
    customer_sample_columns, empty_sample_columns, hardcoded_validations, small_sample_columns,
    true_e2e_demo_columns, true_e2e_demo_story, true_e2e_demo_validations,
};

#[derive(Clone, Debug, PartialEq)]
pub struct CustomerSampleColumns {
    pub customer_ids: Vec<i32>,
    pub names: Vec<&'static str>,
    pub ages: Vec<i32>,
    pub cities: Vec<&'static str>,
    pub salaries: Vec<f64>,
    pub departments: Vec<&'static str>,
    pub start_dates: Vec<&'static str>,
    pub active_flags: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SmallSampleColumns {
    pub ids: Vec<i32>,
    pub names: Vec<&'static str>,
    pub scores: Vec<f64>,
    pub grades: Vec<&'static str>,
    pub passed: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EmptySampleColumns {
    pub text_values: Vec<String>,
    pub integer_values: Vec<i32>,
    pub decimal_values: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrueE2eDemoColumns {
    pub customer_ids: Vec<&'static str>,
    pub names: Vec<&'static str>,
    pub emails: Vec<&'static str>,
    pub statuses: Vec<&'static str>,
    pub regions: Vec<&'static str>,
    pub notes: Vec<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrueE2eDemoStoryHighlight {
    pub field: &'static str,
    pub before: &'static str,
    pub after: &'static str,
    pub explanation: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrueE2eDemoValidationCallout {
    pub title: &'static str,
    pub field: &'static str,
    pub message: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrueE2eDemoStory {
    pub input_label: &'static str,
    pub output_label: &'static str,
    pub input_rows: usize,
    pub expected_output_rows: usize,
    pub preview_budget: usize,
    pub highlights: Vec<TrueE2eDemoStoryHighlight>,
    pub validation_callout: TrueE2eDemoValidationCallout,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampleValidationFact {
    pub name: &'static str,
    pub condition: &'static str,
    pub error_message: &'static str,
    pub description: &'static str,
    pub tags: &'static [&'static str],
    pub color: Option<&'static str>,
    pub index: u32,
}
