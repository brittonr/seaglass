const BASIC_ROW_COUNT: usize = 2;

#[test]
fn basic_fixture_positive_matches_itself() {
    let fixture = basic_uppercase_fixture();
    assert_eq!(fixture.id, BASIC_FIXTURE_ID);
    assert_eq!(fixture.input.rows.len(), BASIC_ROW_COUNT);
    assert!(assert_runtime_observation(&fixture.expected, &fixture.expected).is_ok());
}

#[test]
fn rectangular_check_negative_rejects_ragged_rows() {
    let table = FixtureTable {
        columns: vec!["a".to_string(), "b".to_string()],
        rows: vec![vec![FixtureValue::Integer(1)]],
    };
    let result = assert_table_rectangular(&table);
    let Err(error) = result else {
        panic!("ragged table unexpectedly passed");
    };
    assert!(error.message().contains("has 1 values for 2 columns"));
}

#[test]
fn observation_negative_reports_output_mismatch() {
    let fixture = basic_uppercase_fixture();
    let mut actual = fixture.expected.clone();
    actual.output = Some(FixtureTable {
        columns: vec![BASIC_OUTPUT_COLUMN.to_string()],
        rows: vec![vec![FixtureValue::Text("wrong".to_string())]],
    });
    let result = assert_runtime_observation(&fixture.expected, &actual);
    let Err(error) = result else {
        panic!("mismatched observation unexpectedly passed");
    };
    assert!(error.message().contains("output rows mismatch"));
}
