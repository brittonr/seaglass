#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const CORPUS_ENV: &str = "SEAGLASS_VALIDATION_CORPUS_DIR";
const SEED_RELATIVE_PATH: &str = "upstream/measurements-10000-unique-keys.txt";
const SEED_BYTES: usize = 108_894;
const SEED_ROWS: usize = 10_000;
const SEED_DIGEST: &str = "3ad9d750359335ad2a8dd22affc435f8c069a9be305ea41255465c24af40f26d";
const STATION_COLUMN_INDEX: usize = 0;
const TEMPERATURE_COLUMN_INDEX: usize = 1;
const MEASUREMENT_COLUMN_COUNT: usize = 2;
const FIRST_ROW_NUMBER: usize = 1;
const MIN_TEMPERATURE_C: f64 = -99.9;
const MAX_TEMPERATURE_C: f64 = 99.9;
const EDGE_ACCEPTED_ROWS: usize = 4;
const EDGE_SKIPPED_ROWS: usize = 5;
const EDGE_DUPLICATE_KEYS: usize = 1;
const EDGE_ERROR_ROWS: [usize; EDGE_SKIPPED_ROWS] = [5, 6, 7, 8, 9];
const MAX_MEASUREMENT_INPUT_BYTES: usize = 1_048_576;
const MAX_MEASUREMENT_LINE_BYTES: usize = 4_096;
const TYPE_CONFIDENCE_THRESHOLD: f32 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParseMode {
    Strict,
    Lenient,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RowError {
    row: usize,
    reason: &'static str,
}

#[derive(Debug, Clone)]
struct Measurement {
    station: String,
    temperature_c: f64,
}

#[derive(Debug)]
struct ParseReport {
    measurements: Vec<Measurement>,
    errors: Vec<RowError>,
    duplicate_keys: usize,
}

fn parse_measurements(input: &str, mode: ParseMode) -> Result<ParseReport, Vec<RowError>> {
    debug_assert!(input.len() <= MAX_MEASUREMENT_INPUT_BYTES);
    debug_assert!(!input.contains('\0'));
    let line_count = input.lines().count();
    let mut measurements = Vec::with_capacity(line_count);
    let mut errors = Vec::with_capacity(line_count);
    for (index, line) in input.lines().enumerate() {
        let row = index.saturating_add(FIRST_ROW_NUMBER);
        match parse_measurement(line, row) {
            Ok(measurement) => measurements.push(measurement),
            Err(error) => errors.push(error),
        }
    }
    if mode == ParseMode::Strict && !errors.is_empty() {
        return Err(errors);
    }
    let duplicate_keys = duplicate_key_count(&measurements);
    Ok(ParseReport {
        measurements,
        errors,
        duplicate_keys,
    })
}

fn parse_measurement(line: &str, row: usize) -> Result<Measurement, RowError> {
    debug_assert!(row >= FIRST_ROW_NUMBER);
    debug_assert!(line.len() <= MAX_MEASUREMENT_LINE_BYTES);
    let fields = line.split(';').collect::<Vec<_>>();
    if fields.len() != MEASUREMENT_COLUMN_COUNT {
        return Err(RowError {
            row,
            reason: "field-count",
        });
    }
    let station = fields[STATION_COLUMN_INDEX].trim();
    if station.is_empty() {
        return Err(RowError {
            row,
            reason: "empty-station",
        });
    }
    let temperature = fields[TEMPERATURE_COLUMN_INDEX]
        .parse::<f64>()
        .map_err(|_| RowError {
            row,
            reason: "invalid-temperature",
        })?;
    if !temperature.is_finite() || !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&temperature) {
        return Err(RowError {
            row,
            reason: "temperature-range",
        });
    }
    Ok(Measurement {
        station: station.to_string(),
        temperature_c: temperature,
    })
}

fn duplicate_key_count(measurements: &[Measurement]) -> usize {
    let mut stations = std::collections::HashSet::with_capacity(measurements.len());
    measurements
        .iter()
        .filter(|measurement| !stations.insert(measurement.station.as_str()))
        .count()
}

fn measurement_csv(report: &ParseReport) -> String {
    report
        .measurements
        .iter()
        .map(|measurement| format!("{};{}", measurement.station, measurement.temperature_c))
        .collect::<Vec<_>>()
        .join("\n")
}

fn measurement_config() -> seaglass_data_io::csv::CsvConfig {
    seaglass_data_io::csv::CsvConfig {
        separator_byte: b';',
        quote_char: None,
        has_header: false,
        null_values: vec![String::new()],
        truncate_ragged_lines: false,
        schema_inference_rows: None,
        try_parse_dates: false,
        comment_prefix: None,
        enable_type_inference: true,
        type_inference_rows: None,
        type_confidence_threshold: TYPE_CONFIDENCE_THRESHOLD,
    }
}

fn load_verified_seed(path: &std::path::Path) -> Result<String, String> {
    debug_assert!(path.file_name().is_some());
    debug_assert!(SEED_BYTES > 0);
    let bytes = std::fs::read(path)
        .map_err(|error| format!("missing corpus slice `{}`: {error}", path.display()))?;
    if bytes.len() != SEED_BYTES {
        return Err(format!(
            "corrupt corpus slice `{}`: byte size {} != {SEED_BYTES}",
            path.display(),
            bytes.len()
        ));
    }
    let fingerprint = seaglass_content_identity::fingerprint_canonical_bytes(
        seaglass_content_identity::FingerprintDomain::Artifact,
        &bytes,
    );
    if fingerprint.digest != SEED_DIGEST {
        return Err(format!(
            "corrupt corpus slice `{}`: BLAKE3 identity mismatch",
            path.display()
        ));
    }
    String::from_utf8(bytes).map_err(|error| format!("seed is not UTF-8: {error}"))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "the ignored opt-in test shell receives its verified cache path from the harness"
    )
)]
fn configured_seed_path() -> Result<std::path::PathBuf, String> {
    let cache = std::env::var(CORPUS_ENV)
        .map_err(|_| format!("{CORPUS_ENV} must name the verified corpus cache"))?;
    Ok(std::path::PathBuf::from(cache).join(SEED_RELATIVE_PATH))
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test harness entrypoints remain ordinary functions for discovery"
    )
)]
fn strict_mode_reports_all_malformed_rows_with_context() {
    let input =
        include_str!("../../../../examples/data/validation-corpus/measurements_edge_cases.txt");
    let result = parse_measurements(input, ParseMode::Strict);
    assert!(result.is_err());
    if let Err(errors) = result {
        let rows = errors.iter().map(|error| error.row).collect::<Vec<_>>();
        assert_eq!(rows, EDGE_ERROR_ROWS);
        assert!(errors.iter().any(|error| error.reason == "field-count"));
        assert!(errors
            .iter()
            .any(|error| error.reason == "invalid-temperature"));
        assert!(errors
            .iter()
            .any(|error| error.reason == "temperature-range"));
    }
}

#[test]
fn lenient_mode_reports_skips_boundaries_duplicates_and_infers_types() -> Result<(), String> {
    let input =
        include_str!("../../../../examples/data/validation-corpus/measurements_edge_cases.txt");
    let report = parse_measurements(input, ParseMode::Lenient)
        .map_err(|errors| format!("lenient parse unexpectedly failed: {errors:?}"))?;
    assert_eq!(report.measurements.len(), EDGE_ACCEPTED_ROWS);
    assert_eq!(report.errors.len(), EDGE_SKIPPED_ROWS);
    assert_eq!(report.duplicate_keys, EDGE_DUPLICATE_KEYS);
    assert!(report
        .measurements
        .iter()
        .any(|measurement| measurement.temperature_c == MIN_TEMPERATURE_C));
    assert!(report
        .measurements
        .iter()
        .any(|measurement| measurement.temperature_c == MAX_TEMPERATURE_C));

    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(
        &measurement_csv(&report),
        &measurement_config(),
    )
    .map_err(|error| format!("data-io parser rejected accepted rows: {error}"))?;
    assert_eq!(dataframe.height(), EDGE_ACCEPTED_ROWS);
    assert_eq!(dataframe.width(), MEASUREMENT_COLUMN_COUNT);
    assert!(dataframe
        .columns()
        .get(TEMPERATURE_COLUMN_INDEX)
        .is_some_and(|column| column.dtype().is_numeric()));
    Ok(())
}

#[test]
fn missing_and_corrupt_seed_fail_with_named_diagnostics() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| format!("tempdir: {error}"))?;
    let missing = temp.path().join(SEED_RELATIVE_PATH);
    let missing_error = load_verified_seed(&missing)
        .err()
        .ok_or("missing slice unexpectedly loaded")?;
    assert!(missing_error.contains("missing corpus slice"));
    assert!(missing_error.contains(SEED_RELATIVE_PATH));

    if let Some(parent) = missing.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("create fixture dir: {error}"))?;
    }
    std::fs::write(&missing, b"corrupt").map_err(|error| format!("write corrupt seed: {error}"))?;
    let corrupt_error = load_verified_seed(&missing)
        .err()
        .ok_or("corrupt slice unexpectedly loaded")?;
    assert!(corrupt_error.contains("corrupt corpus slice"));
    assert!(corrupt_error.contains(SEED_RELATIVE_PATH));
    Ok(())
}

#[test]
#[ignore = "opt-in pinned validation corpus rail"]
fn pinned_seed_parses_all_rows_with_inferred_measurement_type() -> Result<(), String> {
    let path = configured_seed_path()?;
    let input = load_verified_seed(&path)?;
    let report = parse_measurements(&input, ParseMode::Strict)
        .map_err(|errors| format!("pinned seed row errors: {errors:?}"))?;
    assert_eq!(report.measurements.len(), SEED_ROWS);
    assert!(report.errors.is_empty());
    assert_eq!(report.duplicate_keys, 0);

    let dataframe =
        seaglass_data_io::csv::read_csv_to_dataframe_with_config(&input, &measurement_config())
            .map_err(|error| format!("parse pinned seed: {error}"))?;
    assert_eq!(dataframe.height(), SEED_ROWS);
    assert_eq!(dataframe.width(), MEASUREMENT_COLUMN_COUNT);
    assert!(dataframe
        .columns()
        .get(TEMPERATURE_COLUMN_INDEX)
        .is_some_and(|column| column.dtype().is_numeric()));
    Ok(())
}
