use super::*;

const FIXTURE_SQL: &str = "select 1";

fn fixture_answer() -> Vec<u8> {
    b"answer-bytes".to_vec()
}

fn fixture_grid() -> Grid {
    Grid {
        headers: vec!["a".to_string(), "b".to_string()],
        rows: vec![vec!["25.52".to_string(), "1998-09-02".to_string()]],
    }
}

#[test]
fn duplicate_backend_admission_fails_closed() {
    let case = admit_tpch_case("fixture", FIXTURE_SQL, &fixture_answer()).expect("case");
    let grid = fixture_grid();
    let headers = grid.headers.clone();
    let rows = grid.rows.clone();
    let engine_obs =
        build_observation(&case, ENGINE_BACKEND_NAME, &headers, &rows).expect("engine obs");
    let duplicate_obs =
        build_observation(&case, ENGINE_BACKEND_NAME, &headers, &rows).expect("dup obs");

    let error = differential_execution_core::admit_independent_backends(
        Some(&engine_obs),
        Some(&duplicate_obs),
    )
    .expect_err("duplicate implementation must fail");
    assert!(matches!(
        error,
        differential_execution_core::IndependenceError::DuplicateImplementation
    ));
}

#[test]
fn single_backend_admission_fails_closed() {
    let case = admit_tpch_case("fixture", FIXTURE_SQL, &fixture_answer()).expect("case");
    let grid = fixture_grid();
    let headers = grid.headers.clone();
    let rows = grid.rows.clone();
    let engine_obs =
        build_observation(&case, ENGINE_BACKEND_NAME, &headers, &rows).expect("engine obs");

    let error = differential_execution_core::admit_independent_backends(Some(&engine_obs), None)
        .expect_err("single backend must fail");
    assert!(matches!(
        error,
        differential_execution_core::IndependenceError::OneBackend
    ));
}

#[test]
fn forced_divergence_is_detected_and_named() {
    let case = admit_tpch_case("fixture", FIXTURE_SQL, &fixture_answer()).expect("case");
    let headers = vec!["a".to_string(), "b".to_string()];
    let engine_rows = vec![vec!["25.52".to_string(), "1998-09-02".to_string()]];
    let duckdb_rows = vec![vec!["99.9".to_string(), "1998-09-02".to_string()]];
    let oracle_rows = vec![vec!["25.52".to_string(), "1998-09-02".to_string()]];

    let engine_obs =
        build_observation(&case, ENGINE_BACKEND_NAME, &headers, &engine_rows).expect("engine");
    let duckdb_obs =
        build_observation(&case, DUCKDB_BACKEND_NAME, &headers, &duckdb_rows).expect("duckdb");
    let oracle_obs =
        build_observation(&case, ORACLE_BACKEND_NAME, &headers, &oracle_rows).expect("oracle");

    let report = differential_execution_core::compare_pairwise(&engine_obs, &duckdb_obs);
    assert!(matches!(
        report.verdict,
        differential_execution_core::ComparisonVerdict::Divergence
    ));
    let mismatch = report
        .mismatch
        .expect("a forced divergence must name a mismatch surface");
    assert!(matches!(
        mismatch.surface,
        differential_execution_core::MismatchSurface::ValueBytes
    ));

    let fixture = differential_execution_core::OracleFixture {
        case: case.identity(),
        normalization: case.profiles().normalization,
        expected: oracle_obs,
    };
    let oracle_report =
        differential_execution_core::classify_with_oracle(&engine_obs, &duckdb_obs, &fixture)
            .expect("oracle classification");
    assert!(matches!(
        oracle_report.left,
        differential_execution_core::OracleClassification::ExactMatch
    ));
    assert!(matches!(
        oracle_report.right,
        differential_execution_core::OracleClassification::Mismatch
    ));
}

#[test]
fn equivalent_decimal_representations_snap_to_shared_bytes() {
    let headers = vec!["a".to_string()];
    let expected = vec![vec!["25.52".to_string()]];
    let engine_rows = vec![vec!["25.5220".to_string()]];
    let duckdb_rows = vec![vec!["25.520000".to_string()]];

    let engine_snapped = snap_grid(
        &Grid {
            headers: headers.clone(),
            rows: engine_rows,
        },
        &headers,
        &expected,
    )
    .expect("engine snap");
    let duckdb_snapped = snap_grid(
        &Grid {
            headers: headers.clone(),
            rows: duckdb_rows,
        },
        &headers,
        &expected,
    )
    .expect("duckdb snap");
    assert_eq!(engine_snapped, duckdb_snapped);
    assert_eq!(
        engine_snapped[0][0], "25.52",
        "a matching representation must snap onto the reference token"
    );
}
