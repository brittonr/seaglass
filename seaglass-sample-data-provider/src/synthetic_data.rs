//! Deterministic synthetic input data generation for bounded pipeline/schema contracts.
//!
//! Functional core: generation depends only on the explicit spec, seed, row count,
//! and mode. Shell callers own file I/O and pipeline loading.

use regex::Regex;
use seaglass_types::pipeline::{validation_item::Validation, Pipeline};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

const DEFAULT_STRING_WIDTH: u64 = 10_000;
const DEFAULT_INT_MIN: i64 = 0;
const DEFAULT_INT_MAX: i64 = 1_000;
const DEFAULT_FLOAT_MIN: f64 = 0.0;
const DEFAULT_FLOAT_MAX: f64 = 1_000.0;
const DEFAULT_DATE_START_DAY: i64 = 18_262; // 2020-01-01 relative to Unix epoch
const DEFAULT_DATE_SPAN_DAYS: u64 = 1_826;
const DEFAULT_REFERENCED_COLUMN_NAME: &str = "value";
const NO_REFERENCED_COLUMNS_WARNING_CODE: &str = "no-referenced-columns";
const PIPELINE_INPUT_DATASET_NAME: &str = "pipeline-input";
const SPLITMIX64_INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;
const UNSUPPORTED_VALIDATION_WARNING_CODE: &str = "unsupported-validation-expression";

/// Requested generation mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SyntheticGenerationMode {
    /// Produce rows intended to satisfy supported constraints.
    #[default]
    Valid,
    /// Include deterministic boundary values for supported constraints.
    Edge,
    /// Include deterministic rows that intentionally violate supported constraints.
    Invalid,
}

impl std::str::FromStr for SyntheticGenerationMode {
    type Err = SyntheticDataError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "valid" => Ok(Self::Valid),
            "edge" => Ok(Self::Edge),
            "invalid" => Ok(Self::Invalid),
            other => Err(SyntheticDataError::InvalidMode {
                mode: other.to_string(),
            }),
        }
    }
}

/// Primitive column type supported by v1 generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SyntheticPrimitiveType {
    String,
    Integer,
    Float,
    Boolean,
    Date,
}

/// One bounded generated input schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyntheticDatasetSpec {
    /// Stable dataset identifier used in summaries and default fixture names.
    pub name: String,
    /// Ordered generated columns.
    pub columns: Vec<SyntheticColumnSpec>,
}

impl SyntheticDatasetSpec {
    /// Construct a spec and normalize deterministic column ordering.
    pub fn new(name: impl Into<String>, mut columns: Vec<SyntheticColumnSpec>) -> Self {
        columns.sort_by(|left, right| left.name.cmp(&right.name));
        Self {
            name: name.into(),
            columns,
        }
    }
}

/// One generated column and its bounded constraints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyntheticColumnSpec {
    pub name: String,
    pub primitive_type: SyntheticPrimitiveType,
    #[serde(default)]
    pub nullable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integer_range: Option<SyntheticIntegerRange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub float_range: Option<SyntheticFloatRange>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enum_values: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_range: Option<SyntheticDateRange>,
}

impl SyntheticColumnSpec {
    pub fn string(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            primitive_type: SyntheticPrimitiveType::String,
            nullable: false,
            integer_range: None,
            float_range: None,
            enum_values: Vec::new(),
            date_range: None,
        }
    }
}

/// Explicit fixture facts extracted by runtime adapters before support-owned inference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntheticPipelineFixtureFacts {
    /// Columns referenced by runtime transformations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transformation_columns: Vec<String>,
    /// Validation facts normalized away from runtime validation structs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub validations: Vec<SyntheticValidationFixtureFact>,
}

impl SyntheticPipelineFixtureFacts {
    /// Build deterministic fixture facts for support-owned synthetic inference.
    pub fn new(
        transformation_columns: Vec<String>,
        validations: Vec<SyntheticValidationFixtureFact>,
    ) -> Self {
        Self {
            transformation_columns: normalize_fact_columns(transformation_columns),
            validations,
        }
    }
}

/// Validation fact consumed by synthetic support code without owning runtime validation types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntheticValidationFixtureFact {
    /// Display name used in warning diagnostics.
    pub name: String,
    /// Optional validation expression inspected by the synthetic support subset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    /// Optional column already associated with the validation by the runtime model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
}

impl SyntheticValidationFixtureFact {
    /// Construct a support-owned validation fact from explicit fields.
    pub fn new(
        name: impl Into<String>,
        expression: Option<String>,
        column: Option<String>,
    ) -> Self {
        Self {
            name: name.into(),
            expression,
            column,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntheticIntegerRange {
    pub min: i64,
    pub max: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SyntheticFloatRange {
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntheticDateRange {
    /// Inclusive lower YYYY-MM-DD bound.
    pub min: String,
    /// Inclusive upper YYYY-MM-DD bound.
    pub max: String,
}

/// Request passed to the deterministic core.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyntheticGenerationRequest {
    pub spec: SyntheticDatasetSpec,
    pub seed: u64,
    pub rows: usize,
    pub mode: SyntheticGenerationMode,
}

/// Generated tabular dataset and summary diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyntheticGenerationResult {
    pub rows: Vec<Vec<String>>,
    pub summary: SyntheticGenerationSummary,
}

/// Machine-readable generation summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntheticGenerationSummary {
    pub dataset: String,
    pub seed: u64,
    pub rows: usize,
    pub mode: SyntheticGenerationMode,
    pub columns: Vec<String>,
    pub warnings: Vec<SyntheticGenerationWarning>,
}

/// Stable warning surfaced to CLI/API callers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntheticGenerationWarning {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
}

/// Generation failures.
#[derive(Debug, Error, PartialEq)]
pub enum SyntheticDataError {
    #[error("synthetic dataset must contain at least one column")]
    EmptySpec,
    #[error("synthetic column '{column}' has an invalid range: min must be <= max")]
    InvalidRange { column: String },
    #[error("unsupported synthetic generation mode '{mode}'")]
    InvalidMode { mode: String },
    #[error("failed to write synthetic CSV: {reason}")]
    CsvWrite { reason: String },
}

/// Runtime adapter: extract explicit fixture facts from a pipeline before inference.
pub fn infer_synthetic_dataset_spec_from_pipeline_adapter(
    pipeline: &Pipeline,
) -> (SyntheticDatasetSpec, Vec<SyntheticGenerationWarning>) {
    let facts = collect_pipeline_fixture_facts(pipeline);
    infer_synthetic_dataset_spec_from_facts(&facts)
}

/// Support-owned core: infer a synthetic spec from explicit fixture facts.
pub fn infer_synthetic_dataset_spec_from_facts(
    facts: &SyntheticPipelineFixtureFacts,
) -> (SyntheticDatasetSpec, Vec<SyntheticGenerationWarning>) {
    let mut columns = BTreeSet::new();
    let mut warnings = Vec::new();

    for column in &facts.transformation_columns {
        columns.insert(column.clone());
    }
    for validation in &facts.validations {
        collect_validation_fact_columns(validation, &mut columns);
    }

    if columns.is_empty() {
        warnings.push(SyntheticGenerationWarning {
            code: NO_REFERENCED_COLUMNS_WARNING_CODE.to_string(),
            message: "pipeline did not expose referenced input columns; using default 'value' string column".to_string(),
            column: None,
        });
        columns.insert(DEFAULT_REFERENCED_COLUMN_NAME.to_string());
    }

    let mut specs = columns
        .into_iter()
        .map(SyntheticColumnSpec::string)
        .collect::<Vec<_>>();

    for validation in &facts.validations {
        apply_supported_validation_fact_constraints(validation, &mut specs, &mut warnings);
    }

    (
        SyntheticDatasetSpec::new(PIPELINE_INPUT_DATASET_NAME, specs),
        warnings,
    )
}

fn collect_pipeline_fixture_facts(pipeline: &Pipeline) -> SyntheticPipelineFixtureFacts {
    let mut transformation_columns = Vec::new();
    let mut validations = Vec::new();

    for node in &pipeline.pipeline {
        for transformation in &node.transformations {
            transformation_columns.push(transformation.column.clone());
        }
        for validation in &node.validations {
            validations.push(validation_fixture_fact_from_adapter(validation));
        }
    }

    SyntheticPipelineFixtureFacts::new(transformation_columns, validations)
}

fn validation_fixture_fact_from_adapter(validation: &Validation) -> SyntheticValidationFixtureFact {
    SyntheticValidationFixtureFact::new(
        validation.name.clone(),
        validation.expression.clone(),
        validation.column.clone(),
    )
}

fn normalize_fact_columns(columns: Vec<String>) -> Vec<String> {
    let mut normalized = columns
        .into_iter()
        .filter(|column| !column.is_empty())
        .collect::<Vec<_>>();
    normalized.sort();
    normalized.dedup();
    normalized
}

/// Generate deterministic rows for a bounded spec.
pub fn generate_synthetic_dataset(
    request: SyntheticGenerationRequest,
) -> Result<SyntheticGenerationResult, SyntheticDataError> {
    validate_spec(&request.spec)?;
    let rows = (0..request.rows)
        .map(|row_index| generate_row(&request.spec.columns, request.seed, row_index, request.mode))
        .collect::<Vec<_>>();
    let columns = request
        .spec
        .columns
        .iter()
        .map(|column| column.name.clone())
        .collect();
    Ok(SyntheticGenerationResult {
        rows,
        summary: SyntheticGenerationSummary {
            dataset: request.spec.name,
            seed: request.seed,
            rows: request.rows,
            mode: request.mode,
            columns,
            warnings: Vec::new(),
        },
    })
}

/// Serialize a generated dataset as RFC4180-compatible CSV bytes.
pub fn synthetic_dataset_to_csv(
    spec: &SyntheticDatasetSpec,
    rows: &[Vec<String>],
) -> Result<Vec<u8>, SyntheticDataError> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    let headers = spec
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .collect::<Vec<_>>();
    writer.write_record(headers).map_err(csv_error)?;
    for row in rows {
        writer.write_record(row).map_err(csv_error)?;
    }
    writer
        .into_inner()
        .map_err(|error| SyntheticDataError::CsvWrite {
            reason: error.to_string(),
        })
}

fn csv_error(error: csv::Error) -> SyntheticDataError {
    SyntheticDataError::CsvWrite {
        reason: error.to_string(),
    }
}

fn collect_validation_fact_columns(
    validation: &SyntheticValidationFixtureFact,
    columns: &mut BTreeSet<String>,
) {
    if let Some(column) = validation
        .column
        .as_deref()
        .filter(|column| !column.is_empty())
    {
        columns.insert(column.to_string());
    }
    if let Some(expression) = validation.expression.as_deref() {
        for column in expression_identifiers(expression) {
            if !is_reserved_identifier(&column) {
                columns.insert(column);
            }
        }
    }
}

fn apply_supported_validation_fact_constraints(
    validation: &SyntheticValidationFixtureFact,
    columns: &mut [SyntheticColumnSpec],
    warnings: &mut Vec<SyntheticGenerationWarning>,
) {
    let Some(expression) = validation.expression.as_deref() else {
        return;
    };

    let mut supported = false;
    supported |= apply_numeric_constraints(expression, columns);
    supported |= apply_enum_constraints(expression, columns);
    supported |= apply_not_null_constraints(expression, columns);

    if !supported {
        warnings.push(SyntheticGenerationWarning {
            code: UNSUPPORTED_VALIDATION_WARNING_CODE.to_string(),
            message: format!(
                "validation '{}' uses constraints outside the v1 synthetic-data subset",
                validation.name
            ),
            column: validation.column.clone(),
        });
    }
}

fn apply_numeric_constraints(expression: &str, columns: &mut [SyntheticColumnSpec]) -> bool {
    let re = Regex::new(r"(?i)\b([A-Za-z_][A-Za-z0-9_]*)\s*(>=|>|<=|<|=)\s*(-?\d+(?:\.\d+)?)")
        .expect("numeric constraint regex is valid");
    let mut changed = false;
    for capture in re.captures_iter(expression) {
        let column_name = &capture[1];
        let operator = &capture[2];
        let value_text = &capture[3];
        if let Some(column) = columns.iter_mut().find(|column| column.name == column_name) {
            changed = true;
            if value_text.contains('.') {
                let value = value_text.parse::<f64>().unwrap_or(DEFAULT_FLOAT_MIN);
                column.primitive_type = SyntheticPrimitiveType::Float;
                let mut range = column.float_range.unwrap_or(SyntheticFloatRange {
                    min: DEFAULT_FLOAT_MIN,
                    max: DEFAULT_FLOAT_MAX,
                });
                match operator {
                    ">=" | ">" => range.min = range.min.max(value),
                    "<=" | "<" => range.max = range.max.min(value),
                    "=" => {
                        range = SyntheticFloatRange {
                            min: value,
                            max: value,
                        }
                    }
                    _ => {}
                }
                column.float_range = Some(range);
            } else {
                let value = value_text.parse::<i64>().unwrap_or(DEFAULT_INT_MIN);
                column.primitive_type = SyntheticPrimitiveType::Integer;
                let mut range = column.integer_range.unwrap_or(SyntheticIntegerRange {
                    min: DEFAULT_INT_MIN,
                    max: DEFAULT_INT_MAX,
                });
                match operator {
                    ">=" | ">" => range.min = range.min.max(value),
                    "<=" | "<" => range.max = range.max.min(value),
                    "=" => {
                        range = SyntheticIntegerRange {
                            min: value,
                            max: value,
                        }
                    }
                    _ => {}
                }
                column.integer_range = Some(range);
            }
        }
    }
    changed
}

fn apply_enum_constraints(expression: &str, columns: &mut [SyntheticColumnSpec]) -> bool {
    let re = Regex::new(r#"(?i)\b([A-Za-z_][A-Za-z0-9_]*)\s+IN\s*\(([^)]*)\)"#)
        .expect("enum constraint regex is valid");
    let mut changed = false;
    for capture in re.captures_iter(expression) {
        let column_name = &capture[1];
        let values = capture[2]
            .split(',')
            .map(|value| {
                value
                    .trim()
                    .trim_matches('\'')
                    .trim_matches('"')
                    .to_string()
            })
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>();
        if values.is_empty() {
            continue;
        }
        if let Some(column) = columns.iter_mut().find(|column| column.name == column_name) {
            column.primitive_type = SyntheticPrimitiveType::String;
            column.enum_values = values;
            changed = true;
        }
    }
    changed
}

fn apply_not_null_constraints(expression: &str, columns: &mut [SyntheticColumnSpec]) -> bool {
    let re = Regex::new(r"(?i)\b([A-Za-z_][A-Za-z0-9_]*)\s+IS\s+NOT\s+NULL")
        .expect("not null regex is valid");
    let mut changed = false;
    for capture in re.captures_iter(expression) {
        let column_name = &capture[1];
        if let Some(column) = columns.iter_mut().find(|column| column.name == column_name) {
            column.nullable = false;
            changed = true;
        }
    }
    changed
}

fn expression_identifiers(expression: &str) -> Vec<String> {
    let expression_without_strings = strip_quoted_segments(expression);
    let re = Regex::new(r"\b[A-Za-z_][A-Za-z0-9_]*\b").expect("identifier regex is valid");
    re.find_iter(&expression_without_strings)
        .map(|item| item.as_str().to_string())
        .collect()
}

fn strip_quoted_segments(expression: &str) -> String {
    let mut stripped = String::with_capacity(expression.len());
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for character in expression.chars() {
        if escaped {
            escaped = false;
            if quote.is_none() {
                stripped.push(character);
            }
            continue;
        }
        if character == '\\' {
            escaped = true;
            if quote.is_none() {
                stripped.push(character);
            }
            continue;
        }
        match quote {
            Some(active_quote) if character == active_quote => quote = None,
            Some(_) => stripped.push(' '),
            None if matches!(character, '\'' | '"') => quote = Some(character),
            None => stripped.push(character),
        }
    }
    stripped
}

fn is_reserved_identifier(identifier: &str) -> bool {
    matches!(
        identifier.to_ascii_uppercase().as_str(),
        "AND" | "OR" | "NOT" | "NULL" | "IS" | "IN" | "TRUE" | "FALSE" | "LIKE"
    )
}

fn validate_spec(spec: &SyntheticDatasetSpec) -> Result<(), SyntheticDataError> {
    if spec.columns.is_empty() {
        return Err(SyntheticDataError::EmptySpec);
    }
    for column in &spec.columns {
        if let Some(range) = column.integer_range {
            if range.min > range.max {
                return Err(SyntheticDataError::InvalidRange {
                    column: column.name.clone(),
                });
            }
        }
        if let Some(range) = column.float_range {
            if range.min > range.max {
                return Err(SyntheticDataError::InvalidRange {
                    column: column.name.clone(),
                });
            }
        }
    }
    Ok(())
}

fn generate_row(
    columns: &[SyntheticColumnSpec],
    seed: u64,
    row_index: usize,
    mode: SyntheticGenerationMode,
) -> Vec<String> {
    columns
        .iter()
        .enumerate()
        .map(|(column_index, column)| generate_value(column, seed, row_index, column_index, mode))
        .collect()
}

fn generate_value(
    column: &SyntheticColumnSpec,
    seed: u64,
    row_index: usize,
    column_index: usize,
    mode: SyntheticGenerationMode,
) -> String {
    if column.nullable && mode == SyntheticGenerationMode::Edge && row_index == 0 {
        return String::new();
    }
    match column.primitive_type {
        SyntheticPrimitiveType::String => {
            generate_string(column, seed, row_index, column_index, mode)
        }
        SyntheticPrimitiveType::Integer => {
            generate_integer(column, seed, row_index, column_index, mode).to_string()
        }
        SyntheticPrimitiveType::Float => {
            format!(
                "{:.3}",
                generate_float(column, seed, row_index, column_index, mode)
            )
        }
        SyntheticPrimitiveType::Boolean => {
            deterministic_bool(seed, row_index, column_index).to_string()
        }
        SyntheticPrimitiveType::Date => generate_date(column, seed, row_index, column_index, mode),
    }
}

fn generate_string(
    column: &SyntheticColumnSpec,
    seed: u64,
    row_index: usize,
    column_index: usize,
    mode: SyntheticGenerationMode,
) -> String {
    if !column.enum_values.is_empty() {
        if mode == SyntheticGenerationMode::Invalid {
            return format!("invalid_{}_{}", column.name, row_index);
        }
        let index = deterministic_index(
            seed,
            row_index,
            column_index,
            column.enum_values.len() as u64,
        );
        return column.enum_values[index as usize].clone();
    }
    format!(
        "{}_{}",
        column.name,
        deterministic_u64(seed, row_index, column_index) % DEFAULT_STRING_WIDTH
    )
}

fn generate_integer(
    column: &SyntheticColumnSpec,
    seed: u64,
    row_index: usize,
    column_index: usize,
    mode: SyntheticGenerationMode,
) -> i64 {
    let range = column.integer_range.unwrap_or(SyntheticIntegerRange {
        min: DEFAULT_INT_MIN,
        max: DEFAULT_INT_MAX,
    });
    match mode {
        SyntheticGenerationMode::Invalid => range.min.saturating_sub(1),
        SyntheticGenerationMode::Edge if row_index % 2 == 0 => range.min,
        SyntheticGenerationMode::Edge => range.max,
        SyntheticGenerationMode::Valid => {
            let span = (range.max - range.min).unsigned_abs().saturating_add(1);
            range.min + deterministic_index(seed, row_index, column_index, span) as i64
        }
    }
}

fn generate_float(
    column: &SyntheticColumnSpec,
    seed: u64,
    row_index: usize,
    column_index: usize,
    mode: SyntheticGenerationMode,
) -> f64 {
    let range = column.float_range.unwrap_or(SyntheticFloatRange {
        min: DEFAULT_FLOAT_MIN,
        max: DEFAULT_FLOAT_MAX,
    });
    match mode {
        SyntheticGenerationMode::Invalid => range.min - 1.0,
        SyntheticGenerationMode::Edge if row_index % 2 == 0 => range.min,
        SyntheticGenerationMode::Edge => range.max,
        SyntheticGenerationMode::Valid => {
            let unit = deterministic_unit(seed, row_index, column_index);
            range.min + ((range.max - range.min) * unit)
        }
    }
}

fn generate_date(
    column: &SyntheticColumnSpec,
    seed: u64,
    row_index: usize,
    column_index: usize,
    mode: SyntheticGenerationMode,
) -> String {
    if mode == SyntheticGenerationMode::Invalid {
        return "not-a-date".to_string();
    }
    let range = column.date_range.clone().unwrap_or(SyntheticDateRange {
        min: "2020-01-01".to_string(),
        max: "2024-12-31".to_string(),
    });
    if mode == SyntheticGenerationMode::Edge {
        return if row_index % 2 == 0 {
            range.min
        } else {
            range.max
        };
    }
    let min_day = epoch_day_from_date(&range.min).unwrap_or(DEFAULT_DATE_START_DAY);
    let max_day =
        epoch_day_from_date(&range.max).unwrap_or(min_day + DEFAULT_DATE_SPAN_DAYS as i64);
    let (min_day, max_day) = if min_day <= max_day {
        (min_day, max_day)
    } else {
        (max_day, min_day)
    };
    let span = u64::try_from(max_day - min_day)
        .unwrap_or(0)
        .saturating_add(1);
    let offset = deterministic_index(seed, row_index, column_index, span) as i64;
    date_string_from_epoch_day(min_day + offset)
}

fn epoch_day_from_date(value: &str) -> Option<i64> {
    let date = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()?;
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1)?;
    Some(date.signed_duration_since(epoch).num_days())
}

fn deterministic_bool(seed: u64, row_index: usize, column_index: usize) -> bool {
    deterministic_u64(seed, row_index, column_index) % 2 == 0
}

fn deterministic_index(seed: u64, row_index: usize, column_index: usize, modulo: u64) -> u64 {
    if modulo == 0 {
        return 0;
    }
    deterministic_u64(seed, row_index, column_index) % modulo
}

fn deterministic_unit(seed: u64, row_index: usize, column_index: usize) -> f64 {
    let value = deterministic_u64(seed, row_index, column_index) >> 11;
    (value as f64) / ((1_u64 << 53) as f64)
}

fn deterministic_u64(seed: u64, row_index: usize, column_index: usize) -> u64 {
    let row = u64::try_from(row_index).unwrap_or(u64::MAX);
    let column = u64::try_from(column_index).unwrap_or(u64::MAX);
    splitmix64(seed ^ row.rotate_left(17) ^ column.rotate_left(41))
}

fn splitmix64(mut state: u64) -> u64 {
    state = state.wrapping_add(SPLITMIX64_INCREMENT);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn date_string_from_epoch_day(day: i64) -> String {
    let absolute_day = i32::try_from(719_163_i64 + day).unwrap_or(719_163);
    let date = chrono::NaiveDate::from_num_days_from_ce_opt(absolute_day)
        .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch date"));
    date.format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_types::pipeline::node::Node;
    use seaglass_types::pipeline::transformation::Transformation;

    fn amount_spec() -> SyntheticDatasetSpec {
        SyntheticDatasetSpec::new(
            "orders",
            vec![
                SyntheticColumnSpec {
                    name: "amount".to_string(),
                    primitive_type: SyntheticPrimitiveType::Integer,
                    nullable: false,
                    integer_range: Some(SyntheticIntegerRange { min: 10, max: 12 }),
                    float_range: None,
                    enum_values: Vec::new(),
                    date_range: None,
                },
                SyntheticColumnSpec {
                    name: "status".to_string(),
                    primitive_type: SyntheticPrimitiveType::String,
                    nullable: false,
                    integer_range: None,
                    float_range: None,
                    enum_values: vec!["new".to_string(), "paid".to_string()],
                    date_range: None,
                },
            ],
        )
    }

    #[test]
    fn valid_generation_is_deterministic_for_same_seed() {
        let request = SyntheticGenerationRequest {
            spec: amount_spec(),
            seed: 42,
            rows: 5,
            mode: SyntheticGenerationMode::Valid,
        };

        let first = generate_synthetic_dataset(request.clone()).expect("generation succeeds");
        let second = generate_synthetic_dataset(request).expect("generation succeeds");

        assert_eq!(first.rows, second.rows);
        assert_eq!(first.summary.columns, vec!["amount", "status"]);
    }

    #[test]
    fn invalid_mode_violates_ranges_and_enums() {
        let request = SyntheticGenerationRequest {
            spec: amount_spec(),
            seed: 7,
            rows: 1,
            mode: SyntheticGenerationMode::Invalid,
        };

        let result = generate_synthetic_dataset(request).expect("generation succeeds");

        assert_eq!(result.rows[0][0], "9");
        assert_eq!(result.rows[0][1], "invalid_status_0");
    }

    #[test]
    fn different_seed_changes_valid_rows() {
        let first = generate_synthetic_dataset(SyntheticGenerationRequest {
            spec: amount_spec(),
            seed: 42,
            rows: 5,
            mode: SyntheticGenerationMode::Valid,
        })
        .expect("first generation succeeds");
        let second = generate_synthetic_dataset(SyntheticGenerationRequest {
            spec: amount_spec(),
            seed: 43,
            rows: 5,
            mode: SyntheticGenerationMode::Valid,
        })
        .expect("second generation succeeds");

        assert_ne!(first.rows, second.rows);
    }

    #[test]
    fn empty_spec_is_rejected() {
        let request = SyntheticGenerationRequest {
            spec: SyntheticDatasetSpec::new("empty", Vec::new()),
            seed: 1,
            rows: 1,
            mode: SyntheticGenerationMode::Valid,
        };

        let error = generate_synthetic_dataset(request).expect_err("empty spec rejects");

        assert_eq!(error, SyntheticDataError::EmptySpec);
    }

    #[test]
    fn invalid_integer_range_is_rejected() {
        let request = SyntheticGenerationRequest {
            spec: SyntheticDatasetSpec::new(
                "bad-range",
                vec![SyntheticColumnSpec {
                    name: "amount".to_string(),
                    primitive_type: SyntheticPrimitiveType::Integer,
                    nullable: false,
                    integer_range: Some(SyntheticIntegerRange { min: 12, max: 10 }),
                    float_range: None,
                    enum_values: Vec::new(),
                    date_range: None,
                }],
            ),
            seed: 1,
            rows: 1,
            mode: SyntheticGenerationMode::Valid,
        };

        let error = generate_synthetic_dataset(request).expect_err("invalid range rejects");

        assert_eq!(
            error,
            SyntheticDataError::InvalidRange {
                column: "amount".to_string()
            }
        );
    }

    #[test]
    fn invalid_mode_text_is_rejected() {
        let error = "bogus"
            .parse::<SyntheticGenerationMode>()
            .expect_err("invalid mode rejects");

        assert_eq!(
            error,
            SyntheticDataError::InvalidMode {
                mode: "bogus".to_string()
            }
        );
    }

    #[test]
    fn inference_collects_columns_and_supported_validation_constraints() {
        let mut node = Node::new("node_1", "Filter");
        node.add_transformation(Transformation::new("Trim", "name", "trim names"));
        node.add_validation(Validation::new(
            "amount range",
            "amount >= 10 AND amount <= 99",
            "amount out of range",
        ));
        node.add_validation(Validation::new(
            "status enum",
            "status IN ('new', 'paid')",
            "bad status",
        ));
        let pipeline = Pipeline::with_nodes(vec![node]);

        let (spec, warnings) = infer_synthetic_dataset_spec_from_pipeline_adapter(&pipeline);

        assert!(warnings.is_empty());
        assert_eq!(
            spec.columns
                .iter()
                .map(|column| column.name.as_str())
                .collect::<Vec<_>>(),
            vec!["amount", "name", "status"]
        );
        let amount = spec
            .columns
            .iter()
            .find(|column| column.name == "amount")
            .unwrap();
        assert_eq!(amount.primitive_type, SyntheticPrimitiveType::Integer);
        assert_eq!(
            amount.integer_range,
            Some(SyntheticIntegerRange { min: 10, max: 99 })
        );
    }

    #[test]
    fn fixture_facts_core_matches_pipeline_adapter() {
        let facts = SyntheticPipelineFixtureFacts::new(
            vec!["name".to_string()],
            vec![
                SyntheticValidationFixtureFact::new(
                    "amount range",
                    Some("amount >= 10 AND amount <= 99".to_string()),
                    None,
                ),
                SyntheticValidationFixtureFact::new(
                    "status enum",
                    Some("status IN ('new', 'paid')".to_string()),
                    None,
                ),
            ],
        );
        let (facts_spec, facts_warnings) = infer_synthetic_dataset_spec_from_facts(&facts);

        let mut node = Node::new("node_1", "Filter");
        node.add_transformation(Transformation::new("Trim", "name", "trim names"));
        node.add_validation(Validation::new(
            "amount range",
            "amount >= 10 AND amount <= 99",
            "amount out of range",
        ));
        node.add_validation(Validation::new(
            "status enum",
            "status IN ('new', 'paid')",
            "bad status",
        ));
        let pipeline = Pipeline::with_nodes(vec![node]);
        let (adapter_spec, adapter_warnings) =
            infer_synthetic_dataset_spec_from_pipeline_adapter(&pipeline);

        assert_eq!(facts_warnings, adapter_warnings);
        assert_eq!(facts_spec, adapter_spec);
    }

    #[test]
    fn empty_fixture_facts_use_default_column_with_diagnostic() {
        let facts = SyntheticPipelineFixtureFacts::new(Vec::new(), Vec::new());

        let (spec, warnings) = infer_synthetic_dataset_spec_from_facts(&facts);

        assert_eq!(spec.columns.len(), 1);
        assert_eq!(spec.columns[0].name, DEFAULT_REFERENCED_COLUMN_NAME);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].code, NO_REFERENCED_COLUMNS_WARNING_CODE);
    }

    #[test]
    fn unsupported_validation_reports_warning() {
        let mut node = Node::new("node_1", "Regex");
        node.add_validation(Validation::new("regex", "name LIKE '^A.*'", "bad name"));
        let pipeline = Pipeline::with_nodes(vec![node]);

        let (_spec, warnings) = infer_synthetic_dataset_spec_from_pipeline_adapter(&pipeline);

        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].code, UNSUPPORTED_VALIDATION_WARNING_CODE);
    }

    #[test]
    fn csv_writer_includes_header_and_rows() {
        let request = SyntheticGenerationRequest {
            spec: amount_spec(),
            seed: 1,
            rows: 2,
            mode: SyntheticGenerationMode::Edge,
        };
        let result = generate_synthetic_dataset(request.clone()).expect("generation succeeds");
        let bytes = synthetic_dataset_to_csv(&request.spec, &result.rows).expect("csv succeeds");
        let text = String::from_utf8(bytes).expect("utf8 csv");

        assert!(text.starts_with("amount,status\n"));
        assert!(text.contains("10,"));
        assert!(text.contains("12,"));
    }
    #[test]
    fn supported_schema_matrix_covers_primitives_ranges_dates_enums_and_nulls() {
        let spec = SyntheticDatasetSpec::new(
            "matrix",
            vec![
                SyntheticColumnSpec {
                    name: "amount".to_string(),
                    primitive_type: SyntheticPrimitiveType::Integer,
                    nullable: false,
                    integer_range: Some(SyntheticIntegerRange { min: -2, max: 2 }),
                    float_range: None,
                    enum_values: Vec::new(),
                    date_range: None,
                },
                SyntheticColumnSpec {
                    name: "ratio".to_string(),
                    primitive_type: SyntheticPrimitiveType::Float,
                    nullable: false,
                    integer_range: None,
                    float_range: Some(SyntheticFloatRange { min: 1.5, max: 2.5 }),
                    enum_values: Vec::new(),
                    date_range: None,
                },
                SyntheticColumnSpec {
                    name: "flag".to_string(),
                    primitive_type: SyntheticPrimitiveType::Boolean,
                    nullable: false,
                    integer_range: None,
                    float_range: None,
                    enum_values: Vec::new(),
                    date_range: None,
                },
                SyntheticColumnSpec {
                    name: "status".to_string(),
                    primitive_type: SyntheticPrimitiveType::String,
                    nullable: false,
                    integer_range: None,
                    float_range: None,
                    enum_values: vec!["new".to_string(), "paid".to_string()],
                    date_range: None,
                },
                SyntheticColumnSpec {
                    name: "event_date".to_string(),
                    primitive_type: SyntheticPrimitiveType::Date,
                    nullable: false,
                    integer_range: None,
                    float_range: None,
                    enum_values: Vec::new(),
                    date_range: Some(SyntheticDateRange {
                        min: "2024-01-01".to_string(),
                        max: "2024-01-03".to_string(),
                    }),
                },
                SyntheticColumnSpec {
                    name: "optional_note".to_string(),
                    primitive_type: SyntheticPrimitiveType::String,
                    nullable: true,
                    integer_range: None,
                    float_range: None,
                    enum_values: Vec::new(),
                    date_range: None,
                },
            ],
        );
        let request = SyntheticGenerationRequest {
            spec,
            seed: 123,
            rows: 3,
            mode: SyntheticGenerationMode::Edge,
        };

        let first = generate_synthetic_dataset(request.clone()).expect("generation succeeds");
        let second = generate_synthetic_dataset(request).expect("generation succeeds");

        assert_eq!(first.rows, second.rows);
        assert_eq!(
            first.summary.columns,
            vec![
                "amount",
                "event_date",
                "flag",
                "optional_note",
                "ratio",
                "status"
            ]
        );
        assert_eq!(first.rows[0][0], "-2");
        assert_eq!(first.rows[1][0], "2");
        assert_eq!(first.rows[0][1], "2024-01-01");
        assert_eq!(first.rows[1][1], "2024-01-03");
        assert!(matches!(first.rows[0][2].as_str(), "true" | "false"));
        assert_eq!(first.rows[0][3], "");
        assert_eq!(first.rows[0][4], "1.500");
        assert_eq!(first.rows[1][4], "2.500");
        assert!(matches!(first.rows[0][5].as_str(), "new" | "paid"));
    }

    #[test]
    fn unsupported_semantic_families_report_diagnostics() {
        let mut node = Node::new("node_1", "JoinAggregateSql");
        node.add_validation(Validation::new(
            "join aggregate sql",
            "orders.amount = customers.amount AND SUM(amount) > 10",
            "unsupported join and aggregate semantics",
        ));
        let pipeline = Pipeline::with_nodes(vec![node]);

        let (_spec, warnings) = infer_synthetic_dataset_spec_from_pipeline_adapter(&pipeline);

        assert!(
            warnings
                .iter()
                .any(|warning| warning.code == "unsupported-validation-expression"),
            "unsupported semantic families should produce diagnostics: {warnings:?}"
        );
    }
}
