/// Comparison, extraction, and sample helpers shared by the rail.

const REL_TOLERANCE: f64 = 0.000_000_001;
const ROUNDING_TOLERANCE_FLOOR: f64 = 0.000_001;
const ROUNDING_HALF_STEP: f64 = 0.51;
const TEN: f64 = 10.0;
const MIDNIGHT_SUFFIX: &str = " 00:00:00";
const SAMPLE_HEAD_ROWS: usize = 100;

fn run_supported_query(
    engine: &mut dyn seaglass_sql::engine::SqlEngine,
    sql: &str,
    query_id: &str,
    answer_path: &std::path::Path,
) -> Result<String, String> {
    let actual = engine
        .execute_sql(sql)
        .map_err(|error| format!("execute: {error}"))?;
    let actual_rows = frame_to_rows(&actual)?;
    let (expected_headers, expected_rows) = parse_answer_file(answer_path)?;
    let actual_headers: Vec<String> = actual
        .get_column_names()
        .iter()
        .map(|name| name.to_string())
        .collect();
    if actual_headers != expected_headers {
        return Err(format!(
            "column order {actual_headers:?} != expected {expected_headers:?}"
        ));
    }
    let column_map = build_column_map(&actual, &expected_headers)?;
    if actual_rows.len() != expected_rows.len() {
        return Err(format!(
            "row count {} != expected {}",
            actual_rows.len(),
            expected_rows.len()
        ));
    }
    let pair = ResultSetPair {
        actual_rows: &actual_rows,
        expected_headers: &expected_headers,
        expected_rows: &expected_rows,
        column_map: &column_map,
    };
    let outcome = run_differential_comparison(query_id, sql, answer_path, &pair)?;
    Ok(format!(
        "{} answer rows matched, case {}",
        outcome.matched_rows, outcome.case_identity_hex
    ))
}

fn build_column_map(
    actual: &polars::prelude::DataFrame,
    expected_headers: &[String],
) -> Result<Vec<usize>, String> {
    let actual_names: Vec<String> = actual
        .get_column_names()
        .iter()
        .map(|name| name.to_string())
        .collect();
    let mut mapping = Vec::with_capacity(expected_headers.len());
    for expected_name in expected_headers {
        match actual_names.iter().position(|name| name == expected_name) {
            Some(position) => mapping.push(position),
            None => {
                return Err(format!(
                    "answer column '{expected_name}' missing from result columns {actual_names:?}"
                ));
            }
        }
    }
    Ok(mapping)
}

fn frame_to_rows(dataframe: &polars::prelude::DataFrame) -> Result<Vec<Vec<String>>, String> {
    let mut rows = Vec::with_capacity(dataframe.height());
    for row_index in 0..dataframe.height() {
        let row = dataframe
            .get_row(row_index)
            .map_err(|error| format!("extract row {row_index}: {error}"))?;
        rows.push(row.0.iter().map(anyvalue_to_string).collect());
    }
    Ok(rows)
}

fn anyvalue_to_string(value: &polars::prelude::AnyValue) -> String {
    match value {
        polars::prelude::AnyValue::String(text) => text.to_string(),
        polars::prelude::AnyValue::Int64(number) => number.to_string(),
        polars::prelude::AnyValue::Int128(number) => number.to_string(),
        polars::prelude::AnyValue::Int32(number) => number.to_string(),
        polars::prelude::AnyValue::UInt32(number) => number.to_string(),
        polars::prelude::AnyValue::UInt128(number) => number.to_string(),
        polars::prelude::AnyValue::Float64(number) => number.to_string(),
        polars::prelude::AnyValue::Float32(number) => number.to_string(),
        polars::prelude::AnyValue::Boolean(flag) => flag.to_string(),
        polars::prelude::AnyValue::Null => "null".to_string(),
        other => format!("{other}"),
    }
}

fn parse_answer_file(
    answer_path: &std::path::Path,
) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let text = std::fs::read_to_string(answer_path)
        .map_err(|error| format!("read {}: {error}", answer_path.display()))?;
    let mut headers = Vec::new();
    let mut data_rows = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let cells: Vec<String> = line.split('|').map(str::trim).map(String::from).collect();
        if index == 0 {
            headers = cells;
        } else {
            data_rows.push(cells);
        }
    }
    if data_rows.is_empty() {
        return Err(format!(
            "answer file {} has no data rows",
            answer_path.display()
        ));
    }
    Ok((headers, data_rows))
}

fn cells_match(actual: &str, expected: &str) -> bool {
    let actual = normalize_timestamp(actual);
    let expected = normalize_timestamp(expected);
    match (actual.parse::<f64>(), expected.parse::<f64>()) {
        (Ok(actual_value), Ok(expected_value)) => {
            let decimals = decimal_places(&expected);
            let rounding_tolerance = ROUNDING_HALF_STEP * TEN.powi(-(decimals as i32));
            let tolerance = ROUNDING_TOLERANCE_FLOOR.max(rounding_tolerance)
                + REL_TOLERANCE * expected_value.abs();
            (actual_value - expected_value).abs() <= tolerance
        }
        _ => actual.trim() == expected.trim(),
    }
}

fn normalize_timestamp(value: &str) -> String {
    match value.strip_suffix(MIDNIGHT_SUFFIX) {
        Some(date_part) => date_part.to_string(),
        None => value.to_string(),
    }
}

fn decimal_places(token: &str) -> usize {
    match token.split_once('.') {
        Some((_, fraction)) => fraction.len(),
        None => 0,
    }
}

fn read_parquet_table(path: &std::path::Path) -> Result<polars::prelude::DataFrame, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    seaglass_data_io::parquet::read_parquet_bytes(
        &bytes,
        seaglass_data_io::parquet::ParquetReadOptions {},
    )
    .map_err(|error| format!("read parquet {}: {error}", path.display()))
}

fn write_samples_if_requested(fixture_dir: &std::path::Path) -> Result<(), String> {
    let Ok(target_dir) = std::env::var(ENV_WRITE_SAMPLES_DIR) else {
        return Ok(());
    };
    let out_dir = std::path::PathBuf::from(target_dir);
    std::fs::create_dir_all(&out_dir)
        .map_err(|error| format!("create sample dir {}: {error}", out_dir.display()))?;
    for (table_name, file_name) in TABLE_FILES {
        let source_path = fixture_dir.join(TABLES_DIR_NAME).join(file_name);
        let dataframe = read_parquet_table(&source_path)?;
        let mut bounded = dataframe.head(Some(SAMPLE_HEAD_ROWS));
        let sample_name = sample_file_name(table_name);
        let destination = out_dir.join(sample_name);
        write_csv_sample(&mut bounded, &destination)?;
        println!("tpch samples: wrote {}", destination.display());
    }
    Ok(())
}

fn write_csv_sample(
    dataframe: &mut polars::prelude::DataFrame,
    destination: &std::path::Path,
) -> Result<(), String> {
    let rows = frame_to_rows(dataframe)?;
    let mut text = String::new();
    let headers: Vec<String> = dataframe
        .get_column_names()
        .iter()
        .map(|name| name.to_string())
        .collect();
    text.push_str(&headers.join(","));
    text.push('\n');
    for row in &rows {
        let cells: Vec<String> = row.iter().map(|cell| csv_field(cell)).collect();
        text.push_str(&cells.join(","));
        text.push('\n');
    }
    std::fs::write(destination, text)
        .map_err(|error| format!("write {}: {error}", destination.display()))
}

fn csv_field(value: &str) -> String {
    let needs_quotes = value.contains(',') || value.contains('"') || value.contains('\n');
    if needs_quotes {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn sample_file_name(table_name: &str) -> String {
    match table_name {
        "customer" => "customer_sample.csv".to_string(),
        "orders" => "orders_sample.csv".to_string(),
        other => format!("{other}.csv"),
    }
}
