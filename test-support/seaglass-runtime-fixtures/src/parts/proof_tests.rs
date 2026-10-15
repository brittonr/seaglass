const TEST_DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn raw_spec() -> RawFixtureSpec {
    RawFixtureSpec {
        id: "fixture".to_string(),
        pipeline_path: "examples/pipeline.ncl".to_string(),
        oracle: "runtime-smoke".to_string(),
        pipeline_identity: TEST_DIGEST.to_string(),
        inputs: vec![InputIdentity {
            path: "examples/input.csv".to_string(),
            digest: TEST_DIGEST.to_string(),
            owners: vec!["fixture".to_string()],
        }],
        expected_exit: 0,
        required_nodes: vec!["load".to_string()],
        validations: vec![ValidationObservation {
            mode: "strict".to_string(),
            minimum_count: 1usize,
        }],
        expected_diagnostic: None,
    }
}

#[test]
fn proof_spec_parses_and_observation_accepts() {
    let spec = ParsedFixtureSpec::parse(raw_spec()).expect("complete spec parses");
    let observation = FixtureObservation {
        exit_code: 0,
        reached_nodes: vec!["load".to_string()],
        validations: vec![ValidationObservation {
            mode: "strict".to_string(),
            minimum_count: 1usize,
        }],
        diagnostic: None,
    };
    let evidence = classify_fixture_observation(&spec, &observation).expect("observation accepts");
    assert_eq!(evidence.fixture_id(), "fixture");
    assert_eq!(evidence.pipeline_identity(), TEST_DIGEST);
}

#[test]
fn proof_spec_rejects_unknown_oracle_empty_nodes_and_missing_identity() {
    let mut unknown = raw_spec();
    unknown.oracle = "other".to_string();
    assert!(matches!(
        ParsedFixtureSpec::parse(unknown),
        Err(FixtureEvidenceError::UnknownOracle(_))
    ));
    let mut empty_nodes = raw_spec();
    empty_nodes.required_nodes.clear();
    assert_eq!(
        ParsedFixtureSpec::parse(empty_nodes),
        Err(FixtureEvidenceError::RequiredNodesEmpty)
    );
    let mut bad_identity = raw_spec();
    bad_identity.pipeline_identity.clear();
    assert!(matches!(
        ParsedFixtureSpec::parse(bad_identity),
        Err(FixtureEvidenceError::IdentityInvalid(_))
    ));
}

#[test]
fn proof_spec_rejects_missing_inputs_owners_and_incompatible_outcome() {
    let mut missing_inputs = raw_spec();
    missing_inputs.inputs.clear();
    assert_eq!(
        ParsedFixtureSpec::parse(missing_inputs),
        Err(FixtureEvidenceError::InputIdentityMissing)
    );
    let mut ownerless = raw_spec();
    ownerless.inputs[0].owners.clear();
    assert!(matches!(
        ParsedFixtureSpec::parse(ownerless),
        Err(FixtureEvidenceError::InputOwnersEmpty(_))
    ));
    let mut incompatible = raw_spec();
    incompatible.oracle = "expected-runtime-failure".to_string();
    assert!(matches!(
        ParsedFixtureSpec::parse(incompatible),
        Err(FixtureEvidenceError::IncompatibleOutcome(_))
    ));
}

#[test]
fn proof_observation_rejects_missing_node_validation_and_diagnostic() {
    let mut raw = raw_spec();
    raw.expected_diagnostic = Some("stable failure".to_string());
    let spec = ParsedFixtureSpec::parse(raw).expect("spec parses");
    let missing_node = FixtureObservation {
        exit_code: 0,
        reached_nodes: Vec::new(),
        validations: vec![ValidationObservation {
            mode: "strict".to_string(),
            minimum_count: 1usize,
        }],
        diagnostic: Some("stable failure".to_string()),
    };
    assert!(matches!(
        classify_fixture_observation(&spec, &missing_node),
        Err(FixtureEvidenceError::RequiredNodeMissing(_))
    ));
    let missing_validation = FixtureObservation {
        exit_code: 0,
        reached_nodes: vec!["load".to_string()],
        validations: Vec::new(),
        diagnostic: Some("stable failure".to_string()),
    };
    assert!(matches!(
        classify_fixture_observation(&spec, &missing_validation),
        Err(FixtureEvidenceError::ValidationMissing(_))
    ));
    let wrong_diagnostic = FixtureObservation {
        exit_code: 0,
        reached_nodes: vec!["load".to_string()],
        validations: vec![ValidationObservation {
            mode: "strict".to_string(),
            minimum_count: 1usize,
        }],
        diagnostic: Some("other failure".to_string()),
    };
    assert!(matches!(
        classify_fixture_observation(&spec, &wrong_diagnostic),
        Err(FixtureEvidenceError::DiagnosticMismatch(_))
    ));
}
