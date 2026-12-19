/// Positive and negative tests for the TPC-H differential integration.

const TEST_SQL: &str = "select 1";
const TEST_HEADERS: [&str; 2] = ["a", "b"];

fn test_headers() -> Vec<String> {
    TEST_HEADERS
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

fn test_column_map() -> Vec<usize> {
    vec![0, 1]
}

fn test_expected_rows() -> Vec<Vec<String>> {
    vec![vec!["25.52".to_string(), "1998-09-02 00:00:00".to_string()]]
}

#[test]
fn agreeing_engine_result_classifies_as_exact_match() -> Result<(), String> {
    // The engine value differs textually but sits inside the historical
    // tolerance, so the snap normalizer must map it onto the answer token.
    let actual_rows = vec![vec!["25.5220".to_string(), "1998-09-02".to_string()]];
    let headers = test_headers();
    let expected_rows = test_expected_rows();
    let column_map = test_column_map();
    let pair = ResultSetPair {
        actual_rows: &actual_rows,
        expected_headers: &headers,
        expected_rows: &expected_rows,
        column_map: &column_map,
    };
    let outcome = compare_result_rows("unit-agree", TEST_SQL, b"answer-bytes", &pair)?;
    assert_eq!(outcome.matched_rows, expected_rows.len());
    assert_eq!(outcome.case_identity_hex.len(), 64);
    Ok(())
}

#[test]
fn diverging_engine_result_reports_verdict_and_cell() -> Result<(), String> {
    let actual_rows = vec![vec!["99.9".to_string(), "1998-09-02".to_string()]];
    let headers = test_headers();
    let expected_rows = test_expected_rows();
    let column_map = test_column_map();
    let pair = ResultSetPair {
        actual_rows: &actual_rows,
        expected_headers: &headers,
        expected_rows: &expected_rows,
        column_map: &column_map,
    };
    let error = match compare_result_rows("unit-diverge", TEST_SQL, b"answer-bytes", &pair) {
        Ok(outcome) => return Err(format!("diverging result must fail, got {outcome:?}")),
        Err(error) => error,
    };
    assert!(error.contains("Divergence"), "verdict missing: {error}");
    assert!(
        error.contains("column 'a'"),
        "cell diagnostic missing: {error}"
    );
    Ok(())
}

#[test]
fn case_identity_binds_sql_and_answer_bytes() -> Result<(), String> {
    let headers = test_headers();
    let expected_rows = test_expected_rows();
    let actual_rows = test_expected_rows();
    let column_map = test_column_map();
    let pair = ResultSetPair {
        actual_rows: &actual_rows,
        expected_headers: &headers,
        expected_rows: &expected_rows,
        column_map: &column_map,
    };
    let base = compare_result_rows("unit-id", TEST_SQL, b"answer-one", &pair)?;
    let same = compare_result_rows("unit-id", TEST_SQL, b"answer-one", &pair)?;
    let changed_answer = compare_result_rows("unit-id", TEST_SQL, b"answer-two", &pair)?;
    let changed_sql = compare_result_rows("unit-id", "select 2", b"answer-one", &pair)?;
    assert_eq!(base.case_identity_hex, same.case_identity_hex);
    assert_ne!(base.case_identity_hex, changed_answer.case_identity_hex);
    assert_ne!(base.case_identity_hex, changed_sql.case_identity_hex);
    Ok(())
}

#[test]
fn ordered_result_chunks_compare_the_boundary_row() -> Result<(), String> {
    let headers = vec!["quantity".to_string()];
    let expected_rows = vec![vec!["1".to_string()]; MAX_ROWS_PER_OBSERVATION + 1];
    let mut actual_rows = expected_rows.clone();
    let column_map = vec![0];
    let pair = ResultSetPair {
        actual_rows: &actual_rows,
        expected_headers: &headers,
        expected_rows: &expected_rows,
        column_map: &column_map,
    };
    let outcome = compare_result_rows("chunk-boundary", TEST_SQL, b"ordered-answer", &pair)?;
    assert_eq!(outcome.matched_rows, MAX_ROWS_PER_OBSERVATION + 1);

    actual_rows[MAX_ROWS_PER_OBSERVATION][0] = "2".to_string();
    let pair = ResultSetPair {
        actual_rows: &actual_rows,
        expected_headers: &headers,
        expected_rows: &expected_rows,
        column_map: &column_map,
    };
    let error = compare_result_rows("chunk-boundary", TEST_SQL, b"ordered-answer", &pair)
        .expect_err("divergence in the next chunk must fail");
    assert!(
        error.contains(&format!(
            "row {} column 'quantity'",
            MAX_ROWS_PER_OBSERVATION
        )),
        "{error}"
    );
    Ok(())
}

#[test]
fn q17_reference_does_not_snap_to_conflicting_hf_answer() -> Result<(), String> {
    let root = find_repo_root().ok_or("could not locate repository root")?;
    let path = answer_path_for_query(&root, &root, "q17")?;
    let (headers, rows) = parse_answer_file(&path)?;
    if headers != ["avg_yearly"] || rows != [vec!["348406.05".to_string()]] {
        return Err(format!("unexpected TPC q17 fixture: {headers:?} {rows:?}"));
    }
    if !cells_match("348406.0542857143", &rows[0][0])
        || cells_match("348406.0542857143", "348406.02")
    {
        return Err("q17 two-decimal comparator confused TPC and HF outputs".into());
    }
    Ok(())
}
