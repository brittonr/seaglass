use super::*;

const EXPECTED_LAST_CUSTOMER_ID: i32 = 1050;
const FIRST_ROW_INDEX: usize = 0;
const LAST_ROW_OFFSET: usize = 1;
const EXPECTED_SAMPLE_NODE_COUNT: usize = 1;
const EXPECTED_TRUE_DEMO_NODE_COUNT: usize = 2;
const TRUE_DEMO_CASE_NORMALIZATION_TRANSFORMS: usize = 2;
const TRUE_DEMO_VALIDATION_NODE_INDEX: usize = 1;
const AGE_RANGE_INDEX_USIZE: usize = 0;
const MAX_SALARY_INDEX_USIZE: usize = 6;
const MISSING_VALIDATIONS_FILE: &str = "target/tmp/missing-provider-sample-validations.ncl";

#[test]
fn customer_sample_facts_have_expected_shape_and_values() {
    let columns = customer_sample_columns();

    assert_eq!(columns.customer_ids.len(), FULL_SAMPLE_ROW_COUNT);
    assert_eq!(columns.names.len(), FULL_SAMPLE_ROW_COUNT);
    assert_eq!(columns.ages.len(), FULL_SAMPLE_ROW_COUNT);
    assert_eq!(columns.customer_ids[FIRST_ROW_INDEX], CUSTOMER_ID_START);
    assert_eq!(
        columns.customer_ids[columns.customer_ids.len().saturating_sub(LAST_ROW_OFFSET)],
        EXPECTED_LAST_CUSTOMER_ID
    );
    assert!(columns.ages.contains(&INVALID_LOW_AGE));
    assert!(columns.ages.contains(&INVALID_HIGH_AGE));
    assert!(columns
        .salaries
        .iter()
        .any(|salary| *salary < f64::default()));
    assert!(columns
        .salaries
        .iter()
        .any(|salary| *salary > SALARY_OUTLIER_THRESHOLD));
}

#[test]
fn customer_sample_dataframe_preserves_legacy_shape() -> Result<(), Box<dyn std::error::Error>> {
    let dataframe = create_sample_dataset()?;
    let names: Vec<String> = dataframe
        .get_column_names()
        .iter()
        .map(|name| name.to_string())
        .collect();

    assert_eq!(dataframe.height(), FULL_SAMPLE_ROW_COUNT);
    assert_eq!(dataframe.width(), FULL_SAMPLE_COLUMN_COUNT);
    assert!(names.contains(&CUSTOMER_ID_COLUMN.to_string()));
    assert!(names.contains(&NAME_COLUMN.to_string()));
    assert!(names.contains(&AGE_COLUMN.to_string()));
    assert!(names.contains(&CITY_COLUMN.to_string()));
    assert!(names.contains(&SALARY_COLUMN.to_string()));
    assert!(names.contains(&DEPARTMENT_COLUMN.to_string()));
    assert!(names.contains(&START_DATE_COLUMN.to_string()));
    assert!(names.contains(&IS_ACTIVE_COLUMN.to_string()));
    Ok(())
}

#[test]
fn small_and_empty_sample_adapters_preserve_legacy_shapes() -> Result<(), Box<dyn std::error::Error>>
{
    let small = create_small_sample_dataset()?;
    let empty = create_empty_dataset()?;

    assert_eq!(small.height(), SMALL_SAMPLE_ROW_COUNT);
    assert_eq!(small.width(), SMALL_SAMPLE_COLUMN_COUNT);
    assert_eq!(empty.height(), facts::EMPTY_SAMPLE_ROW_COUNT);
    assert_eq!(empty.width(), facts::EMPTY_SAMPLE_COLUMN_COUNT);
    Ok(())
}

#[test]
fn sample_pipeline_contains_demo_node_and_validation_facts() {
    let (pipeline, result) = create_sample_pipeline();

    assert!(!result.sample_data_failed);
    assert!(pipeline.file_loaded);
    assert_eq!(pipeline.pipeline.len(), EXPECTED_SAMPLE_NODE_COUNT);
    let Some(node) = pipeline.pipeline.first() else {
        panic!("sample pipeline should contain a node");
    };
    assert_eq!(node.validations.len(), SAMPLE_VALIDATION_COUNT);
    assert_eq!(
        node.validations[AGE_RANGE_INDEX_USIZE].name,
        "Age Range Check"
    );
    assert_eq!(
        node.validations[MAX_SALARY_INDEX_USIZE].color.as_deref(),
        Some("#4ECDC4")
    );
    assert_eq!(pipeline.selected_node_id.as_deref(), Some(node.id.as_str()));
}

#[test]
fn true_e2e_demo_pipeline_contains_fixture_facts() {
    let (pipeline, result) = create_true_e2e_demo_pipeline();

    assert!(!result.sample_data_failed);
    assert!(pipeline.file_loaded);
    assert_eq!(pipeline.pipeline.len(), EXPECTED_TRUE_DEMO_NODE_COUNT);
    assert_eq!(pipeline.original_df.height(), TRUE_E2E_DEMO_ROW_COUNT);
    assert!(pipeline.metadata.description.contains(TRUE_E2E_DEMO_TITLE));
    assert!(pipeline
        .metadata
        .tags
        .contains(&"true-e2e-demo".to_string()));
    let Some(normalize_node) = pipeline.pipeline.first() else {
        panic!("true E2E demo should contain a normalize node");
    };
    assert_eq!(
        normalize_node.transformations.len(),
        TRUE_E2E_DEMO_COLUMN_COUNT.saturating_add(TRUE_DEMO_CASE_NORMALIZATION_TRANSFORMS)
    );
    let Some(validation_node) = pipeline.pipeline.get(TRUE_DEMO_VALIDATION_NODE_INDEX) else {
        panic!("true E2E demo should contain a validation node");
    };
    assert_eq!(
        validation_node.validations.len(),
        TRUE_E2E_DEMO_VALIDATION_COUNT
    );
    assert_eq!(
        TRUE_E2E_DEMO_EXPECTED_VALIDATION_ISSUES,
        TRUE_E2E_DEMO_VALIDATION_COUNT
    );
}

#[test]
fn true_e2e_demo_story_facts_are_fixture_owned() {
    let story = true_e2e_demo_story_facts();

    assert_eq!(story.input_rows, TRUE_E2E_DEMO_ROW_COUNT);
    assert_eq!(story.expected_output_rows, TRUE_E2E_DEMO_ROW_COUNT);
    assert_eq!(story.preview_budget, TRUE_E2E_DEMO_ROW_COUNT);
    assert!(story.input_label.contains("Dirty"));
    assert!(story.output_label.contains("Transformed"));
    assert_eq!(story.highlights.len(), TRUE_E2E_DEMO_ROW_COUNT);
    assert!(story
        .highlights
        .iter()
        .any(|highlight| highlight.field == NAME_COLUMN));
    assert!(story
        .highlights
        .iter()
        .any(|highlight| highlight.field == EMAIL_COLUMN));
    assert!(story
        .highlights
        .iter()
        .any(|highlight| highlight.field == STATUS_COLUMN));
    assert_eq!(story.validation_callout.field, STATUS_COLUMN);
    assert!(story
        .validation_callout
        .message
        .contains("local validation moment"));
}

#[test]
fn invalid_customer_fact_lengths_return_structured_error() {
    let mut columns = customer_sample_columns();
    let removed_name = columns.names.pop();
    assert!(removed_name.is_some());

    let result = customer_sample_dataframe_from_columns(columns);

    assert!(matches!(
        result,
        Err(SampleDataProviderError::InvalidFacts {
            owner: _,
            field: NAMES_FIELD,
            expected_len: FULL_SAMPLE_ROW_COUNT,
            actual_len,
        }) if actual_len == FULL_SAMPLE_ROW_COUNT.saturating_sub(LAST_ROW_OFFSET)
    ));
}

#[test]
fn invalid_true_e2e_demo_fact_lengths_return_structured_error() {
    let mut columns = true_e2e_demo_columns();
    let removed_email = columns.emails.pop();
    assert!(removed_email.is_some());

    let result = true_e2e_demo_dataframe_from_columns(columns);

    assert!(matches!(
        result,
        Err(SampleDataProviderError::InvalidFacts {
            owner: _,
            field: facts::EMAILS_FIELD,
            expected_len: TRUE_E2E_DEMO_ROW_COUNT,
            actual_len,
        }) if actual_len == TRUE_E2E_DEMO_ROW_COUNT.saturating_sub(LAST_ROW_OFFSET)
    ));
}

#[test]
fn invalid_pipeline_facts_return_structured_error_without_panic() {
    let mut columns = customer_sample_columns();
    let removed_salary = columns.salaries.pop();
    assert!(removed_salary.is_some());

    let result = try_create_sample_pipeline_with_columns(columns, build_hardcoded_validations());

    assert!(matches!(
        result,
        Err(SampleDataProviderError::InvalidFacts {
            owner: _,
            field: SALARIES_FIELD,
            expected_len: FULL_SAMPLE_ROW_COUNT,
            actual_len,
        }) if actual_len == FULL_SAMPLE_ROW_COUNT.saturating_sub(LAST_ROW_OFFSET)
    ));
}

#[test]
fn missing_nickel_file_returns_load_error() {
    let path = std::path::Path::new(MISSING_VALIDATIONS_FILE);

    let result = load_sample_validations_from_path(path);

    assert!(result.is_err());
    if let Err(error) = result {
        assert!(!error.to_string().trim().is_empty());
    }
}
