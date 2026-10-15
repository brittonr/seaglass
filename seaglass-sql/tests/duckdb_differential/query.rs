/// Executes one query through the Seaglass engine and through DuckDB, admits
/// both as independent backends, compares pairwise, and classifies both
/// against the official-answer fixture.
fn run_cross_engine_query(
    engine: &mut dyn SqlEngine,
    duckdb: &duckdb::Connection,
    sql: &str,
    query_id: &str,
    answer_path: &std::path::Path,
) -> Result<String, String> {
    let (expected_headers, expected_rows) = parse_answer_file(answer_path)?;

    let engine_grid = execute_engine_grid(engine, sql)?;
    let duckdb_grid = run_duckdb_grid(duckdb, sql)?;

    // Reuse the oracle / engine row canonicalization so both engines snap
    // onto the same reference tokens and stay raw on real divergence.
    let oracle_rows: Vec<Vec<String>> = expected_rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| canonical_reference_cell(cell))
                .collect()
        })
        .collect();
    let engine_rows = snap_grid(&engine_grid, &expected_headers, &expected_rows)?;
    let duckdb_rows = snap_grid(&duckdb_grid, &expected_headers, &expected_rows)?;

    let answer_bytes = std::fs::read(answer_path)
        .map_err(|error| format!("read {}: {error}", answer_path.display()))?;
    let case = admit_tpch_case(query_id, sql, &answer_bytes)?;

    let engine_observation =
        build_observation(&case, ENGINE_BACKEND_NAME, &expected_headers, &engine_rows)?;
    let duckdb_observation =
        build_observation(&case, DUCKDB_BACKEND_NAME, &expected_headers, &duckdb_rows)?;
    let oracle_observation =
        build_observation(&case, ORACLE_BACKEND_NAME, &expected_headers, &oracle_rows)?;

    classify_observations(
        query_id,
        &case,
        &engine_observation,
        &duckdb_observation,
        oracle_observation,
    )
}

fn execute_engine_grid(engine: &mut dyn SqlEngine, sql: &str) -> Result<Grid, String> {
    let dataframe = engine
        .execute_sql(sql)
        .map_err(|error| format!("seaglass execute: {error}"))?;
    Ok(Grid {
        headers: dataframe
            .get_column_names()
            .iter()
            .map(|name| name.to_string())
            .collect(),
        rows: frame_to_rows(&dataframe)?,
    })
}

fn classify_observations(
    query_id: &str,
    case: &differential_execution_core::ExecutionCase,
    engine: &differential_execution_core::AdmittedObservation,
    duckdb: &differential_execution_core::AdmittedObservation,
    oracle: differential_execution_core::AdmittedObservation,
) -> Result<String, String> {
    differential_execution_core::admit_independent_backends(Some(engine), Some(duckdb))
        .map_err(|error| format!("{query_id}: independence admission failed: {error:?}"))?;

    let report = differential_execution_core::compare_pairwise(engine, duckdb);
    let fixture = differential_execution_core::OracleFixture {
        case: case.identity(),
        normalization: case.profiles().normalization,
        expected: oracle,
    };
    let oracle_report = differential_execution_core::classify_with_oracle(engine, duckdb, &fixture)
        .map_err(|error| format!("{query_id}: oracle classification rejected: {error:?}"))?;

    match (
        report.verdict,
        oracle_report.left,
        oracle_report.right,
        report.mismatch,
    ) {
        (
            differential_execution_core::ComparisonVerdict::Agreement,
            differential_execution_core::OracleClassification::ExactMatch,
            differential_execution_core::OracleClassification::ExactMatch,
            _,
        ) => Ok(format!("case {}", case.identity().to_hex())),
        (_, _, _, mismatch) => Err(format!(
            "{query_id}: cross-engine verdict {:?} with oracle {:?}/{:?}; mismatch {:?}",
            report.verdict, oracle_report.left, oracle_report.right, mismatch,
        )),
    }
}

/// Builds an observation grid from a raw engine or DuckDB result, verifying
/// that every official answer column exists (positionally by name) and
/// snapping each cell onto its reference token when it matches.
fn snap_grid(
    grid: &Grid,
    expected_headers: &[String],
    expected_rows: &[Vec<String>],
) -> Result<Vec<Vec<String>>, String> {
    if grid.rows.len() != expected_rows.len() {
        return Err(format!(
            "row count {} != expected {}",
            grid.rows.len(),
            expected_rows.len()
        ));
    }
    if grid.headers != expected_headers {
        return Err(format!(
            "column order {:?} != expected {:?}",
            grid.headers, expected_headers
        ));
    }
    let mut snapped = Vec::with_capacity(grid.rows.len());
    for (row_index, actual_row) in grid.rows.iter().enumerate() {
        let expected_row = &expected_rows[row_index];
        let mapped: Vec<String> = actual_row
            .iter()
            .zip(expected_row.iter())
            .map(|(actual_cell, expected_cell)| canonical_engine_cell(actual_cell, expected_cell))
            .collect();
        snapped.push(mapped);
    }
    Ok(snapped)
}
