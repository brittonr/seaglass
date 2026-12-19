/// Differential-execution integration for the TPC-H rail.
///
/// Each supported query becomes one admitted differential case from the
/// pinned `differential-execution-core` crate. The SQL engine result and the
/// selected TPC-H reference (HF artifact or TPC q17 validation sample) are
/// compared under the same oracle classification rules. Agreement plus an
/// exact oracle match yields the pass verdict; any divergence names its
/// bounded mismatch surface.
///
/// Normalization profile `answer-grid-snap-v1`: cells are compared under the
/// historical tolerance rules (`cells_match`). Engine cells that match their
/// reference token are snapped onto that token so equivalent values carry
/// identical canonical bytes; non-matching cells stay raw, so a divergence
/// remains visible at the byte surface.

const DIFFERENTIAL_IDENTITY_DOMAIN: &[u8] = b"seaglass.tpch.differential.v1";
const CANONICAL_VALUE_SCHEMA_NAME: &[u8] = b"tpch-result-rows-v1";
const NORMALIZER_NAME: &[u8] = b"answer-grid-snap-v1";
const ENGINE_BACKEND_NAME: &[u8] = b"seaglass-sql-engine";
const ORACLE_BACKEND_NAME: &[u8] = b"tpch-selected-reference";
const ADAPTER_NAME: &[u8] = b"tpch-answer-rail-adapter-v1";
/// Bound on ordered semantic events per observation; this rail emits none.
const MAX_OBSERVATION_EVENTS: u32 = 1024;
/// Bound on framed result bytes per observation; large result sets are admitted
/// in ordered chunks rather than weakening this one-mebibyte limit.
const MAX_OBSERVATION_VALUE_BYTES: u32 = 1_048_576;
/// Bounded ordered row windows keep each admitted observation small.
const MAX_ROWS_PER_OBSERVATION: usize = 1_000;
/// Bound on set-valued metadata entries; this rail emits none.
const MAX_OBSERVATION_SET_METADATA: u32 = 64;

#[derive(Debug)]
struct DifferentialOutcome {
    case_identity_hex: String,
    matched_rows: usize,
}

/// One aligned engine-versus-answer result set pair.
struct ResultSetPair<'a> {
    actual_rows: &'a [Vec<String>],
    expected_headers: &'a [String],
    expected_rows: &'a [Vec<String>],
    column_map: &'a [usize],
}

fn derive_identity(
    label: &[u8],
    parts: &[&[u8]],
) -> Result<differential_execution_core::Identity, String> {
    let mut framed_parts: Vec<&[u8]> = Vec::with_capacity(parts.len().saturating_add(1));
    framed_parts.push(label);
    framed_parts.extend_from_slice(parts);
    differential_execution_core::Identity::derive(DIFFERENTIAL_IDENTITY_DOMAIN, &framed_parts)
        .map_err(|error| format!("derive identity '{label:?}': {error:?}"))
}

fn table_set_identity() -> Result<differential_execution_core::Identity, String> {
    let mut joined = Vec::new();
    for (table_name, file_name) in TABLE_FILES {
        joined.extend_from_slice(table_name.as_bytes());
        joined.push(b'|');
        joined.extend_from_slice(file_name.as_bytes());
        joined.push(b'\n');
    }
    derive_identity(b"initial-state", &[&joined])
}

fn admit_tpch_case(
    query_id: &str,
    sql: &str,
    answer_bytes: &[u8],
) -> Result<differential_execution_core::ExecutionCase, String> {
    let tables = table_set_identity()?;
    let draft = differential_execution_core::CaseDraft {
        program: Some(derive_identity(b"program", &[sql.as_bytes()])?),
        arguments: Some(derive_identity(
            b"arguments",
            &[query_id.as_bytes(), tables.as_bytes()],
        )?),
        initial_state: Some(derive_identity(
            b"initial-state-admitted",
            &[tables.as_bytes()],
        )?),
        effects: Some(derive_identity(b"effects", &[b"pure-read-query"])?),
        backend_cohort: Some(derive_identity(b"backend-cohort", &[b"sql-engines"])?),
        runtime_cohort: Some(derive_identity(
            b"runtime-cohort",
            &[env!("CARGO_PKG_VERSION").as_bytes()],
        )?),
        resources: Some(derive_identity(b"resources", &[b"bounded-host-query"])?),
        adapter_contract: Some(derive_identity(b"adapter-contract", &[ADAPTER_NAME])?),
        normalization: Some(derive_identity(
            b"normalization",
            &[NORMALIZER_NAME, answer_bytes],
        )?),
    };
    differential_execution_core::admit_case(draft)
        .map_err(|error| format!("admit case {query_id}: {error:?}"))
}

/// Length-frames headers and rows into deterministic canonical bytes.
fn frame_result_rows(headers: &[String], rows: &[Vec<String>]) -> Result<Vec<u8>, String> {
    let row_count = u64::try_from(rows.len())
        .map_err(|_| "result row count exceeds frame limit".to_string())?;
    let column_count = u64::try_from(headers.len())
        .map_err(|_| "result column count exceeds frame limit".to_string())?;
    let mut framed = Vec::new();
    framed.extend_from_slice(&row_count.to_le_bytes());
    framed.extend_from_slice(&column_count.to_le_bytes());
    for cell in headers {
        framed.extend_from_slice(&cell_length_bytes(cell)?);
        framed.extend_from_slice(cell.as_bytes());
    }
    for row in rows {
        let cells = u64::try_from(row.len())
            .map_err(|_| "row cell count exceeds frame limit".to_string())?;
        framed.extend_from_slice(&cells.to_le_bytes());
        for cell in row {
            framed.extend_from_slice(&cell_length_bytes(cell)?);
            framed.extend_from_slice(cell.as_bytes());
        }
    }
    Ok(framed)
}

/// Encodes one cell's byte length as a little-endian u64 frame header.
fn cell_length_bytes(cell: &str) -> Result<[u8; 8], String> {
    let length_bytes =
        u64::try_from(cell.len()).map_err(|_| "cell length exceeds frame limit".to_string())?;
    Ok(length_bytes.to_le_bytes())
}

fn build_observation(
    case: &differential_execution_core::ExecutionCase,
    backend_name: &[u8],
    headers: &[String],
    rows: &[Vec<String>],
) -> Result<differential_execution_core::AdmittedObservation, String> {
    let backend_implementation = derive_identity(b"backend-implementation", &[backend_name])?;
    let adapter_implementation = derive_identity(b"adapter-implementation", &[ADAPTER_NAME])?;
    let value = differential_execution_core::CanonicalValue {
        schema: derive_identity(b"value-schema", &[CANONICAL_VALUE_SCHEMA_NAME])?,
        bytes: frame_result_rows(headers, rows)?,
    };
    let bounds = differential_execution_core::ObservationBounds::new(
        MAX_OBSERVATION_EVENTS,
        MAX_OBSERVATION_VALUE_BYTES,
        MAX_OBSERVATION_SET_METADATA,
    )
    .map_err(|error| format!("observation bounds rejected: {error:?}"))?;
    differential_execution_core::admit_observation(
        case,
        differential_execution_core::NormalizedObservation {
            case: case.identity(),
            profiles: differential_execution_core::ObservationProfiles::from(case.profiles()),
            backend_implementation,
            adapter_implementation,
            value,
            events: Vec::new(),
            trap: differential_execution_core::OptionalOutcome::Absent,
            interrupt: differential_execution_core::OptionalOutcome::Absent,
            resource: differential_execution_core::ResourceOutcome {
                class: derive_identity(b"resource-class", &[b"query-completed"])?,
                detail: derive_identity(b"resource-detail", &[b"bounded-host-query"])?,
            },
            final_state: derive_identity(b"final-state", &[b"result-set-emitted"])?,
            set_metadata: Vec::new(),
        },
        bounds,
    )
    .map_err(|error| format!("admit observation rejected: {error:?}"))
}

/// Canonical form of a reference-answer cell.
fn canonical_reference_cell(expected: &str) -> String {
    normalize_timestamp(expected.trim())
}

/// Canonical form of an engine cell under `answer-grid-snap-v1`.
fn canonical_engine_cell(actual: &str, expected: &str) -> String {
    if cells_match(actual, expected) {
        canonical_reference_cell(expected)
    } else {
        normalize_timestamp(actual.trim())
    }
}

fn run_differential_comparison(
    query_id: &str,
    sql: &str,
    answer_path: &std::path::Path,
    pair: &ResultSetPair<'_>,
) -> Result<DifferentialOutcome, String> {
    let answer_bytes = std::fs::read(answer_path)
        .map_err(|error| format!("read {}: {error}", answer_path.display()))?;
    compare_result_rows(query_id, sql, &answer_bytes, pair)
}

fn compare_result_rows(
    query_id: &str,
    sql: &str,
    answer_bytes: &[u8],
    pair: &ResultSetPair<'_>,
) -> Result<DifferentialOutcome, String> {
    if pair.actual_rows.len() != pair.expected_rows.len() {
        return Err(format!(
            "row count {} != expected {}",
            pair.actual_rows.len(),
            pair.expected_rows.len()
        ));
    }
    let case = admit_tpch_case(query_id, sql, answer_bytes)?;
    for offset in (0..pair.expected_rows.len()).step_by(MAX_ROWS_PER_OBSERVATION) {
        let end = offset.saturating_add(MAX_ROWS_PER_OBSERVATION).min(pair.expected_rows.len());
        let chunk = ResultSetPair {
            actual_rows: &pair.actual_rows[offset..end],
            expected_headers: pair.expected_headers,
            expected_rows: &pair.expected_rows[offset..end],
            column_map: pair.column_map,
        };
        compare_result_chunk(query_id, &case, &chunk, offset)?;
    }
    Ok(DifferentialOutcome {
        case_identity_hex: case.identity().to_hex(),
        matched_rows: pair.expected_rows.len(),
    })
}

fn compare_result_chunk(
    query_id: &str,
    case: &differential_execution_core::ExecutionCase,
    pair: &ResultSetPair<'_>,
    row_offset: usize,
) -> Result<(), String> {
    let oracle_rows: Vec<Vec<String>> = pair
        .expected_rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| canonical_reference_cell(cell))
                .collect()
        })
        .collect();
    let mut engine_rows: Vec<Vec<String>> = Vec::with_capacity(pair.actual_rows.len());
    for (row_index, actual_row) in pair.actual_rows.iter().enumerate() {
        let expected_row = &pair.expected_rows[row_index];
        let mut mapped_row = Vec::with_capacity(pair.expected_headers.len());
        for (column_index, _header) in pair.expected_headers.iter().enumerate() {
            let mapped = pair.column_map[column_index];
            mapped_row.push(canonical_engine_cell(
                &actual_row[mapped],
                &expected_row[column_index],
            ));
        }
        engine_rows.push(mapped_row);
    }

    let engine_observation = build_observation(
        case,
        ENGINE_BACKEND_NAME,
        pair.expected_headers,
        &engine_rows,
    )?;
    let oracle_observation = build_observation(
        case,
        ORACLE_BACKEND_NAME,
        pair.expected_headers,
        &oracle_rows,
    )?;

    let report =
        differential_execution_core::compare_pairwise(&engine_observation, &oracle_observation);
    let fixture = differential_execution_core::OracleFixture {
        case: case.identity(),
        normalization: case.profiles().normalization,
        expected: oracle_observation.clone(),
    };
    let oracle_report = differential_execution_core::classify_with_oracle(
        &engine_observation,
        &oracle_observation,
        &fixture,
    )
    .map_err(|error| format!("{query_id}: oracle classification rejected: {error:?}"))?;

    match (report.verdict, oracle_report.left) {
        (
            differential_execution_core::ComparisonVerdict::Agreement,
            differential_execution_core::OracleClassification::ExactMatch,
        ) => Ok(()),
        (verdict, classification) => Err(format!(
            "{query_id}: differential verdict {verdict:?} with oracle {classification:?}; {}",
            first_divergence(query_id, pair, row_offset)
                .unwrap_or_else(|| "no per-cell divergence found".to_string())
        )),
    }
}

/// Locates the first cell the historical tolerance rules reject.
fn first_divergence(query_id: &str, pair: &ResultSetPair<'_>, row_offset: usize) -> Option<String> {
    for (row_index, expected_row) in pair.expected_rows.iter().enumerate() {
        let actual_row = &pair.actual_rows[row_index];
        for (column_index, expected_cell) in expected_row.iter().enumerate() {
            let mapped = pair.column_map[column_index];
            let actual_cell = &actual_row[mapped];
            if !cells_match(actual_cell, expected_cell) {
                let header = pair
                    .expected_headers
                    .get(column_index)
                    .map(String::as_str)
                    .unwrap_or("?");
                return Some(format!(
                    "{query_id} first divergent cell at row {} column \
                     '{header}': '{actual_cell}' != '{expected_cell}'",
                    row_offset + row_index
                ));
            }
        }
    }
    None
}
