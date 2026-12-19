/// Executes one query through the Seaglass engine and DuckDB, admits both as
/// independent backends, compares pairwise, and classifies both against the
/// selected reference (HF artifact or TPC q17 validation sample).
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

    if engine_grid.headers != expected_headers || duckdb_grid.headers != expected_headers {
        return Err(format!(
            "column order engine {:?}, DuckDB {:?} != expected {:?}",
            engine_grid.headers, duckdb_grid.headers, expected_headers
        ));
    }
    if engine_grid.rows.len() != expected_rows.len()
        || duckdb_grid.rows.len() != expected_rows.len()
    {
        return Err(format!(
            "row count engine {}, DuckDB {} != expected {}",
            engine_grid.rows.len(),
            duckdb_grid.rows.len(),
            expected_rows.len()
        ));
    }
    let answer_bytes = std::fs::read(answer_path)
        .map_err(|error| format!("read {}: {error}", answer_path.display()))?;
    let case = admit_tpch_case(query_id, sql, &answer_bytes)?;

    // Keep the same one-mebibyte admission bound even for large answers:
    // compare every aligned row in consecutive, bounded observations.
    for offset in (0..expected_rows.len()).step_by(MAX_ROWS_PER_OBSERVATION) {
        let end = offset.saturating_add(MAX_ROWS_PER_OBSERVATION).min(expected_rows.len());
        let answer_chunk = &expected_rows[offset..end];
        let oracle_rows: Vec<Vec<String>> = answer_chunk
            .iter()
            .map(|row| row.iter().map(|cell| canonical_reference_cell(cell)).collect())
            .collect();
        let engine_rows = snap_grid(
            &engine_grid.headers,
            &engine_grid.rows[offset..end],
            &expected_headers,
            answer_chunk,
        )?;
        let duckdb_rows = snap_grid(
            &duckdb_grid.headers,
            &duckdb_grid.rows[offset..end],
            &expected_headers,
            answer_chunk,
        )?;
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
        )?;
    }
    Ok(format!("case {}", case.identity().to_hex()))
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
/// that every selected reference column exists (positionally by name) and
/// snapping each cell onto its reference token when it matches.
fn snap_grid(
    actual_headers: &[String],
    actual_rows: &[Vec<String>],
    expected_headers: &[String],
    expected_rows: &[Vec<String>],
) -> Result<Vec<Vec<String>>, String> {
    if actual_rows.len() != expected_rows.len() {
        return Err(format!(
            "row count {} != expected {}",
            actual_rows.len(),
            expected_rows.len()
        ));
    }
    if actual_headers != expected_headers {
        return Err(format!(
            "column order {:?} != expected {:?}",
            actual_headers, expected_headers
        ));
    }
    let mut snapped = Vec::with_capacity(actual_rows.len());
    for (row_index, actual_row) in actual_rows.iter().enumerate() {
        let expected_row = &expected_rows[row_index];
        if actual_row.len() != expected_headers.len()
            || expected_row.len() != expected_headers.len()
        {
            return Err(format!(
                "row {row_index} width {} != expected {} columns (answer width {})",
                actual_row.len(),
                expected_headers.len(),
                expected_row.len()
            ));
        }
        let mapped: Vec<String> = actual_row
            .iter()
            .zip(expected_row.iter())
            .map(|(actual_cell, expected_cell)| canonical_engine_cell(actual_cell, expected_cell))
            .collect();
        snapped.push(mapped);
    }
    Ok(snapped)
}
