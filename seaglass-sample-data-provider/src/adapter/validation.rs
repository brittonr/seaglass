//! Deterministic sample-column shape validation.

const CUSTOMER_SAMPLE_OWNER: &str = "customer sample facts";
const SMALL_SAMPLE_OWNER: &str = "small sample facts";
const EMPTY_SAMPLE_OWNER: &str = "empty sample facts";
const TRUE_E2E_DEMO_OWNER: &str = "true E2E demo facts";

struct LengthCheck<'a> {
    owner: &'static str,
    expected_len: usize,
    fields: &'a [(&'static str, usize)],
}

pub fn validate_customer_sample_columns(
    columns: &crate::facts::CustomerSampleColumns,
) -> super::SampleDataProviderResult<()> {
    validate_lengths(LengthCheck {
        owner: CUSTOMER_SAMPLE_OWNER,
        expected_len: crate::facts::FULL_SAMPLE_ROW_COUNT,
        fields: &[
            (crate::facts::CUSTOMER_IDS_FIELD, columns.customer_ids.len()),
            (crate::facts::NAMES_FIELD, columns.names.len()),
            (crate::facts::AGES_FIELD, columns.ages.len()),
            (crate::facts::CITIES_FIELD, columns.cities.len()),
            (crate::facts::SALARIES_FIELD, columns.salaries.len()),
            (crate::facts::DEPARTMENTS_FIELD, columns.departments.len()),
            (crate::facts::START_DATES_FIELD, columns.start_dates.len()),
            (crate::facts::ACTIVE_FLAGS_FIELD, columns.active_flags.len()),
        ],
    })
}

pub fn validate_small_sample_columns(
    columns: &crate::facts::SmallSampleColumns,
) -> super::SampleDataProviderResult<()> {
    validate_lengths(LengthCheck {
        owner: SMALL_SAMPLE_OWNER,
        expected_len: crate::facts::SMALL_SAMPLE_ROW_COUNT,
        fields: &[
            (crate::facts::IDS_FIELD, columns.ids.len()),
            (crate::facts::NAMES_FIELD, columns.names.len()),
            (crate::facts::SCORES_FIELD, columns.scores.len()),
            (crate::facts::GRADES_FIELD, columns.grades.len()),
            (crate::facts::PASSED_FIELD, columns.passed.len()),
        ],
    })
}

pub fn validate_empty_sample_columns(
    columns: &crate::facts::EmptySampleColumns,
) -> super::SampleDataProviderResult<()> {
    validate_lengths(LengthCheck {
        owner: EMPTY_SAMPLE_OWNER,
        expected_len: crate::facts::EMPTY_SAMPLE_ROW_COUNT,
        fields: &[
            (crate::facts::EMPTY_COLUMN_1, columns.text_values.len()),
            (crate::facts::EMPTY_COLUMN_2, columns.integer_values.len()),
            (crate::facts::EMPTY_COLUMN_3, columns.decimal_values.len()),
        ],
    })
}

pub fn validate_true_e2e_demo_columns(
    columns: &crate::facts::TrueE2eDemoColumns,
) -> super::SampleDataProviderResult<()> {
    validate_lengths(LengthCheck {
        owner: TRUE_E2E_DEMO_OWNER,
        expected_len: crate::facts::TRUE_E2E_DEMO_ROW_COUNT,
        fields: &[
            (crate::facts::CUSTOMER_IDS_FIELD, columns.customer_ids.len()),
            (crate::facts::NAMES_FIELD, columns.names.len()),
            (crate::facts::EMAILS_FIELD, columns.emails.len()),
            (crate::facts::STATUSES_FIELD, columns.statuses.len()),
            (crate::facts::REGIONS_FIELD, columns.regions.len()),
            (crate::facts::NOTES_FIELD, columns.notes.len()),
        ],
    })
}

pub(super) fn validate_demo_count(actual_len: usize) -> super::SampleDataProviderResult<()> {
    validate_lengths(LengthCheck {
        owner: TRUE_E2E_DEMO_OWNER,
        expected_len: crate::facts::TRUE_E2E_DEMO_VALIDATION_COUNT,
        fields: &[("validations", actual_len)],
    })
}

fn validate_lengths(request: LengthCheck<'_>) -> super::SampleDataProviderResult<()> {
    for (field, actual_len) in request.fields {
        if *actual_len != request.expected_len {
            return Err(super::SampleDataProviderError::InvalidFacts {
                owner: request.owner,
                field,
                expected_len: request.expected_len,
                actual_len: *actual_len,
            });
        }
    }
    Ok(())
}
