use super::*;

const TEST_LIMIT_BYTES: u64 = 32;
const TEST_REFERENCE: &str = "mapping.ncl";

fn file_params(reference: &str) -> std::collections::HashMap<String, String> {
    std::collections::HashMap::from([
        (SOURCE_PARAMETER.to_string(), FILE_KIND.to_string()),
        (PATH_PARAMETER.to_string(), reference.to_string()),
    ])
}

fn test_limit() -> Limit {
    Limit::new(TEST_LIMIT_BYTES).expect("test limit should be valid")
}

#[test]
fn inline_content_needs_no_observation() -> Result<(), Error> {
    let params = file_params("{\"mappings\":[]}");
    let prepared = prepare_params(TRANSFORMATION_NAME, &params, None, test_limit())?;

    assert_eq!(prepared, params);
    Ok(())
}

#[test]
fn supplied_observation_replaces_reference() -> Result<(), Error> {
    let params = file_params(TEST_REFERENCE);
    let content = "{\"mappings\":[]}".to_string();
    let observation = Observation {
        reference: TEST_REFERENCE.to_string(),
        byte_count: u64::try_from(content.len()).expect("test content length should fit"),
        content: content.clone(),
    };
    let prepared = prepare_params(
        TRANSFORMATION_NAME,
        &params,
        Some(&observation),
        test_limit(),
    )?;

    assert_eq!(prepared.get(PATH_PARAMETER), Some(&content));
    assert_eq!(
        prepared.get(SOURCE_PARAMETER).map(String::as_str),
        Some(FILE_KIND)
    );
    Ok(())
}

#[test]
fn missing_observation_is_rejected() {
    let error = prepare_params(
        TRANSFORMATION_NAME,
        &file_params(TEST_REFERENCE),
        None,
        test_limit(),
    )
    .expect_err("file reference should require supplied content");

    assert_eq!(
        error,
        Error::ObservationRequired {
            reference: TEST_REFERENCE.to_string(),
        }
    );
}

#[test]
fn mismatched_observation_is_rejected() {
    let observation = Observation {
        reference: "other.ncl".to_string(),
        content: "x = 1".to_string(),
        byte_count: u64::try_from("x = 1".len()).expect("test content length should fit"),
    };
    let error = prepare_params(
        TRANSFORMATION_NAME,
        &file_params(TEST_REFERENCE),
        Some(&observation),
        test_limit(),
    )
    .expect_err("mismatched source facts should fail");

    assert!(matches!(error, Error::ReferenceMismatch { .. }));
}

#[test]
fn oversized_and_malformed_observations_are_rejected() {
    let oversized = Observation {
        reference: TEST_REFERENCE.to_string(),
        content: "x".repeat(usize::try_from(TEST_LIMIT_BYTES + 1).expect("test length should fit")),
        byte_count: TEST_LIMIT_BYTES + 1,
    };
    assert!(matches!(
        validate_observation(&oversized, test_limit()),
        Err(Error::Oversized { .. })
    ));

    let malformed = Observation {
        reference: TEST_REFERENCE.to_string(),
        content: "\0".to_string(),
        byte_count: 1,
    };
    assert!(matches!(
        validate_observation(&malformed, test_limit()),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn invalid_limits_are_rejected() {
    assert!(matches!(Limit::new(0), Err(Error::InvalidLimit { .. })));
    assert!(matches!(
        Limit::new(MAX_LIMIT_BYTES + 1),
        Err(Error::InvalidLimit { .. })
    ));
}
