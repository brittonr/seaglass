#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use chrono::{DateTime, Utc};
use polars::prelude::*;
use seaglass_content_identity::{fingerprint_canonical_bytes, FingerprintDomain};
use seaglass_types::pipeline::Pipeline;
use seaglass_ui_model::Severity;
use seaglass_validation::advanced::{
    AdvancedValidationEngine, AdvancedValidationRule, DataQualityRule, ExecutionContext,
    RuleCategory,
};

const CORPUS_ENV: &str = "SEAGLASS_VALIDATION_CORPUS_DIR";
const DEFECT_PATH: &str = "flights-weather-defects.parquet";
const CLEAN_PATH: &str = "flights-weather-clean.parquet";
const DEFECT_BYTES: usize = 4_992;
const CLEAN_BYTES: usize = 4_865;
const DEFECT_DIGEST: &str = "26d1fa4fbd12006cf0f276b03021d9db3c9d08db02fbf146d41c8f4ec318e5fc";
const CLEAN_DIGEST: &str = "fc6d3f1bb54867088363de55092dee31ad01389d22cd5dbb6e6ad1ee845c0f32";
const SLICE_ROWS: usize = 64;
const EXPECTED_RULE_COUNT: usize = 3;
const COMPLETE_RATIO: f64 = 1.0;

const WEATHER_MISSING_MIN: usize = 11;
const WEATHER_MISSING_MAX: usize = 11;
const DEPARTURE_MISSING_MIN: usize = 38;
const DEPARTURE_MISSING_MAX: usize = 38;
const INVALID_CODE_MIN: usize = 0;
const INVALID_CODE_MAX: usize = 0;
const TIME_IDENTITY_MIN: usize = 16;
const TIME_IDENTITY_MAX: usize = 16;
const CLEAN_ISSUE_COUNT: usize = 0;

const WEATHER_COLUMN: &str = "wx_origin_temp_c";
const WEATHER_MISSING_COLUMN: &str = "wx_origin_obs_missing";
const DEPARTURE_COLUMN: &str = "actual_dep_utc";
const TIME_IDENTITY_COLUMN: &str = "time_identity_violation";
const CARRIER_COLUMN: &str = "operating_carrier";
const ORIGIN_COLUMN: &str = "origin_iata";
const DESTINATION_COLUMN: &str = "dest_iata";
const CARRIER_PATTERN: &str = r"^[A-Z0-9]{2}$";
const AIRPORT_PATTERN: &str = r"^[A-Z]{3}$";

#[derive(Debug, Clone, Copy)]
struct SliceIdentity {
    path: &'static str,
    bytes: usize,
    digest: &'static str,
}

const DEFECT_SLICE: SliceIdentity = SliceIdentity {
    path: DEFECT_PATH,
    bytes: DEFECT_BYTES,
    digest: DEFECT_DIGEST,
};
const CLEAN_SLICE: SliceIdentity = SliceIdentity {
    path: CLEAN_PATH,
    bytes: CLEAN_BYTES,
    digest: CLEAN_DIGEST,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IssueCounts {
    missing_weather: usize,
    missing_departure: usize,
    invalid_codes: usize,
    time_identity: usize,
}

#[derive(Debug, Clone, Copy)]
struct CountBound {
    label: &'static str,
    actual: usize,
    min: usize,
    max: usize,
}

fn configured_cache() -> Result<std::path::PathBuf, String> {
    std::env::var(CORPUS_ENV)
        .map(std::path::PathBuf::from)
        .map_err(|_| format!("{CORPUS_ENV} must name the verified corpus cache"))
}

fn load_verified_slice(
    cache: &std::path::Path,
    identity: SliceIdentity,
) -> Result<DataFrame, String> {
    let path = cache.join(identity.path);
    let bytes = std::fs::read(&path)
        .map_err(|error| format!("missing corpus slice `{}`: {error}", path.display()))?;
    if bytes.len() != identity.bytes {
        return Err(format!(
            "corrupt corpus slice `{}`: byte size {} != {}",
            path.display(),
            bytes.len(),
            identity.bytes
        ));
    }
    let fingerprint = fingerprint_canonical_bytes(FingerprintDomain::Artifact, &bytes);
    if fingerprint.digest != identity.digest {
        return Err(format!(
            "corrupt corpus slice `{}`: BLAKE3 identity mismatch",
            path.display()
        ));
    }
    ParquetReader::new(std::io::Cursor::new(bytes))
        .finish()
        .map_err(|error| format!("read verified slice `{}`: {error}", path.display()))
}

fn bool_issue_count(dataframe: &DataFrame, column: &str) -> Result<usize, String> {
    let values = dataframe
        .column(column)
        .map_err(|error| format!("column `{column}`: {error}"))?
        .bool()
        .map_err(|error| format!("boolean column `{column}`: {error}"))?;
    Ok(values
        .iter()
        .filter(|value| value.is_none_or(|value| value))
        .count())
}

fn invalid_string_count(
    dataframe: &DataFrame,
    column: &str,
    pattern: &str,
) -> Result<usize, String> {
    let regex =
        regex::Regex::new(pattern).map_err(|error| format!("compile `{pattern}`: {error}"))?;
    let values = dataframe
        .column(column)
        .map_err(|error| format!("column `{column}`: {error}"))?
        .str()
        .map_err(|error| format!("string column `{column}`: {error}"))?;
    Ok(values
        .iter()
        .filter(|value| value.is_none_or(|value| !regex.is_match(value)))
        .count())
}

fn issue_counts(dataframe: &DataFrame) -> Result<IssueCounts, String> {
    let weather_marker = bool_issue_count(dataframe, WEATHER_MISSING_COLUMN)?;
    let weather_nulls = dataframe
        .column(WEATHER_COLUMN)
        .map_err(|error| format!("column `{WEATHER_COLUMN}`: {error}"))?
        .null_count();
    let missing_departure = dataframe
        .column(DEPARTURE_COLUMN)
        .map_err(|error| format!("column `{DEPARTURE_COLUMN}`: {error}"))?
        .null_count();
    let invalid_codes = invalid_string_count(dataframe, CARRIER_COLUMN, CARRIER_PATTERN)?
        .saturating_add(invalid_string_count(
            dataframe,
            ORIGIN_COLUMN,
            AIRPORT_PATTERN,
        )?)
        .saturating_add(invalid_string_count(
            dataframe,
            DESTINATION_COLUMN,
            AIRPORT_PATTERN,
        )?);
    Ok(IssueCounts {
        missing_weather: weather_marker.max(weather_nulls),
        missing_departure,
        invalid_codes,
        time_identity: bool_issue_count(dataframe, TIME_IDENTITY_COLUMN)?,
    })
}

fn assert_bound(bound: CountBound) {
    assert!(
        (bound.min..=bound.max).contains(&bound.actual),
        "{} count {} outside expected {}..={}",
        bound.label,
        bound.actual,
        bound.min,
        bound.max
    );
}

fn assert_defect_bounds(counts: IssueCounts) {
    for bound in [
        CountBound {
            label: "missing-weather",
            actual: counts.missing_weather,
            min: WEATHER_MISSING_MIN,
            max: WEATHER_MISSING_MAX,
        },
        CountBound {
            label: "missing-departure",
            actual: counts.missing_departure,
            min: DEPARTURE_MISSING_MIN,
            max: DEPARTURE_MISSING_MAX,
        },
        CountBound {
            label: "invalid-carrier-or-airport-code",
            actual: counts.invalid_codes,
            min: INVALID_CODE_MIN,
            max: INVALID_CODE_MAX,
        },
        CountBound {
            label: "time-identity-violation",
            actual: counts.time_identity,
            min: TIME_IDENTITY_MIN,
            max: TIME_IDENTITY_MAX,
        },
    ] {
        assert_bound(bound);
    }
}

fn quality_rule(id: &str, column: &str) -> AdvancedValidationRule {
    AdvancedValidationRule {
        id: id.to_string(),
        name: id.to_string(),
        description: format!("{column} must be complete"),
        rule_type: RuleCategory::DataQuality,
        severity: Severity::Error,
        enabled: true,
        created_at: DateTime::UNIX_EPOCH,
        updated_at: DateTime::UNIX_EPOCH,
        author: Some("benchmark-validation-corpus".to_string()),
        tags: vec!["real-world-corpus".to_string()],
        custom_expression: None,
        data_quality_rule: Some(DataQualityRule {
            column: column.to_string(),
            min_completeness: Some(COMPLETE_RATIO),
            max_null_rate: None,
            min_unique_rate: None,
            max_outlier_rate: None,
            value_range: None,
            allowed_values: None,
            pattern: None,
            statistical_bounds: None,
        }),
        cross_pipeline_rule: None,
        applies_to_nodes: Vec::new(),
        applies_to_columns: vec![column.to_string()],
        execution_context: ExecutionContext::PostNode,
    }
}

fn validation_results(
    dataframe: &DataFrame,
) -> Result<Vec<seaglass_validation::advanced::ValidationRuleResult>, String> {
    let mut engine = AdvancedValidationEngine::new();
    for rule in [
        quality_rule("weather-complete", WEATHER_COLUMN),
        quality_rule("departure-complete", DEPARTURE_COLUMN),
        quality_rule("carrier-complete", CARRIER_COLUMN),
    ] {
        engine
            .add_rule(rule)
            .map_err(|error| format!("add corpus rule: {error}"))?;
    }
    let mut pipeline = Pipeline::new();
    pipeline.add_node(Some("Corpus".to_string()), Some("original".to_string()))
        .map_err(|error| format!("add corpus node: {error}"))?;
    Ok(engine.validate_pipeline_at(
        &pipeline,
        ExecutionContext::PostNode,
        None,
        Some(dataframe),
        DateTime::<Utc>::UNIX_EPOCH,
    ))
}

#[test]
fn missing_and_corrupt_flights_slice_fail_with_named_diagnostics() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| format!("tempdir: {error}"))?;
    let missing_error = load_verified_slice(temp.path(), DEFECT_SLICE)
        .err()
        .ok_or("missing slice unexpectedly loaded")?;
    assert!(missing_error.contains("missing corpus slice"));
    assert!(missing_error.contains(DEFECT_PATH));

    let path = temp.path().join(DEFECT_PATH);
    std::fs::write(&path, b"corrupt").map_err(|error| format!("write corrupt slice: {error}"))?;
    let corrupt_error = load_verified_slice(temp.path(), DEFECT_SLICE)
        .err()
        .ok_or("corrupt slice unexpectedly loaded")?;
    assert!(corrupt_error.contains("corrupt corpus slice"));
    assert!(corrupt_error.contains(DEFECT_PATH));
    Ok(())
}

#[test]
#[ignore = "opt-in pinned validation corpus rail"]
fn flights_slice_reports_expected_rule_family_counts() -> Result<(), String> {
    let dataframe = load_verified_slice(&configured_cache()?, DEFECT_SLICE)?;
    assert_eq!(dataframe.height(), SLICE_ROWS);
    let counts = issue_counts(&dataframe)?;
    assert_defect_bounds(counts);

    let results = validation_results(&dataframe)?;
    assert_eq!(results.len(), EXPECTED_RULE_COUNT);
    assert_eq!(results.iter().filter(|result| !result.passed).count(), 2);
    assert!(results
        .iter()
        .any(|result| result.rule_id == "carrier-complete" && result.passed));
    Ok(())
}

#[test]
#[ignore = "opt-in pinned validation corpus rail"]
fn clean_flights_subset_has_zero_false_positives() -> Result<(), String> {
    let dataframe = load_verified_slice(&configured_cache()?, CLEAN_SLICE)?;
    assert_eq!(dataframe.height(), SLICE_ROWS);
    let counts = issue_counts(&dataframe)?;
    assert_eq!(counts.missing_weather, CLEAN_ISSUE_COUNT);
    assert_eq!(counts.missing_departure, CLEAN_ISSUE_COUNT);
    assert_eq!(counts.invalid_codes, CLEAN_ISSUE_COUNT);
    assert_eq!(counts.time_identity, CLEAN_ISSUE_COUNT);

    let results = validation_results(&dataframe)?;
    assert_eq!(results.len(), EXPECTED_RULE_COUNT);
    assert!(results.iter().all(|result| result.passed));
    Ok(())
}
