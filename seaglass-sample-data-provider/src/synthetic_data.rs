//! Deterministic synthetic input data generation for bounded pipeline/schema contracts.
//!
//! Functional core: generation depends only on the explicit spec, seed, row count,
//! and mode. Shell callers own file I/O and pipeline loading.

use polars::prelude::{IntoLazy, SerReader};
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_platform_core::download::payload::{
    CsvFormulaPolicy, Exported, csv_escaped_header_collision, escape_csv_formula_field,
};
use seaglass_sql::WhereClauseAdapter;
use seaglass_types::{
    pipeline::{Pipeline, validation_item::Validation},
    validation::ValidationMode,
};
use serde::{Deserialize, Serialize};
use sqlparser::ast::{BinaryOperator, DataType, Expr, UnaryOperator, Value};
use std::{borrow::Cow, collections::BTreeSet};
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
        match value.trim().to_ascii_lowercase().as_str() {
            "valid" => Ok(Self::Valid),
            "edge" => Ok(Self::Edge),
            "invalid" => Ok(Self::Invalid),
            _ => Err(SyntheticDataError::InvalidMode {
                mode: value.to_string(),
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

impl SyntheticPrimitiveType {
    /// Name used in spec diagnostics, matching the JSON spelling.
    fn as_str(&self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Integer => "integer",
            Self::Float => "float",
            Self::Boolean => "boolean",
            Self::Date => "date",
        }
    }
}

/// One bounded generated input schema.
///
/// Unknown fields are refused: a misspelled `integer_range` would otherwise generate the
/// column from the default range and silently publish a fixture that is not the one the
/// document describes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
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
    /// Internal: a numeric rule narrowed this text enum, so invalid mode must emit a numeric
    /// violation rather than an `invalid_...` string (a numeric bound would not evaluate).
    #[serde(skip)]
    pub numeric_enum: bool,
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
            numeric_enum: false,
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
    /// Optional `where_clause` limiting the rows the rule checks; its columns are
    /// generated too, and verification applies the rule only where it is true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub where_clause: Option<String>,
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
            where_clause: None,
        }
    }

    /// Limit the rule to the rows `where_clause` selects.
    pub fn with_where_clause(mut self, where_clause: Option<String>) -> Self {
        self.where_clause = where_clause;
        self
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

/// Serialized pipeline fixture; enforced rules are checked on nonempty output.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticPipelineFixture {
    /// Constraints inferred from the pipeline's referenced columns and rules.
    pub spec: SyntheticDatasetSpec,
    /// Raw generated rows and diagnostics, before CSV formula protection.
    pub generation: SyntheticGenerationResult,
    /// Exact formula-protected CSV bytes read back for rule verification.
    pub csv: Exported<Vec<u8>>,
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
    #[error("synthetic dataset name must not be empty")]
    EmptyDatasetName,
    #[error("synthetic column '{column}' is defined more than once")]
    DuplicateColumn { column: String },
    #[error("synthetic column name must not be empty or whitespace-only")]
    EmptyColumnName,
    #[error("synthetic column name must not contain a NUL byte")]
    NulInColumnName,
    #[error("synthetic string enum value must not contain a NUL byte")]
    NulInEnumValue,
    #[error("synthetic column '{column}' has an invalid range: min must be <= max")]
    InvalidRange { column: String },
    #[error(
        "synthetic {primitive_type} column '{column}' cannot use {field}; it applies only to {expected} columns"
    )]
    InapplicableConstraint {
        column: String,
        field: &'static str,
        primitive_type: &'static str,
        expected: &'static str,
    },
    #[error(
        "synthetic integer column '{column}' has no representable value outside its range in invalid mode"
    )]
    NoInvalidInteger { column: String },
    #[error(
        "synthetic column '{column}' has an invalid {bound} date bound '{value}': expected a YYYY-MM-DD calendar date"
    )]
    InvalidDateBound {
        column: String,
        bound: &'static str,
        value: String,
    },
    #[error("unsupported synthetic generation mode '{mode}'")]
    InvalidMode { mode: String },
    #[error("unsupported validation '{rule}': {reason}")]
    UnsupportedRule { rule: String, reason: String },
    #[error("validation '{rule}' cannot be satisfied in {mode:?} mode")]
    UnsatisfiableRule {
        rule: String,
        mode: SyntheticGenerationMode,
    },
    #[error(
        "generated row {row} in {mode:?} mode did not {expectation} validation '{rule}': {reason}"
    )]
    RuleCheck {
        row: usize,
        mode: SyntheticGenerationMode,
        rule: String,
        expectation: &'static str,
        reason: String,
    },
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
/// Generate from enabled, non-Skip pipeline rules, rejecting unsupported
/// predicates rather than producing rows that merely look valid. Like the
/// executor, this does not treat `active` as an execution gate. Each expression
/// is compiled and evaluated by the executor's Polars SQL adapter.
/// Nonempty output is checked by reading the serialized CSV with the native
/// pipeline's header, delimiter, and type-inference settings.
pub fn generate_synthetic_dataset_from_pipeline_adapter(
    pipeline: &Pipeline,
    seed: u64,
    rows: usize,
    mode: SyntheticGenerationMode,
) -> Result<SyntheticPipelineFixture, SyntheticDataError> {
    let facts = collect_pipeline_fixture_facts(pipeline);
    let (mut spec, warnings) = infer_synthetic_dataset_spec_from_facts(&facts);
    // `IS NOT NULL` has no numeric boundary to step past, so invalid mode writes a null
    // cell instead: verification then sees the rule fail.
    let mut null_violations = Vec::new();
    let mut not_null_rule_name = None;
    for rule in &facts.validations {
        let expression =
            rule.expression
                .as_deref()
                .ok_or_else(|| SyntheticDataError::UnsupportedRule {
                    rule: rule.name.clone(),
                    reason: "missing expression".to_string(),
                })?;
        let parsed = seaglass_sql::parse_sql(expression).map_err(|error| {
            SyntheticDataError::UnsupportedRule {
                rule: rule.name.clone(),
                reason: error.to_string(),
            }
        })?;
        let present_column = (mode == SyntheticGenerationMode::Invalid)
            .then(|| present_value_rule_column(parsed.as_sqlparser_expr()))
            .flatten()
            .map(str::to_string);
        if apply_rule_expr(parsed.as_sqlparser_expr(), &mut spec.columns).is_err() {
            if is_supported_rule_expr(parsed.as_sqlparser_expr()) {
                return Err(SyntheticDataError::UnsatisfiableRule {
                    rule: rule.name.clone(),
                    mode,
                });
            }
            return Err(SyntheticDataError::UnsupportedRule {
                rule: rule.name.clone(),
                reason: "expression is outside the supported conjunction of column constraints"
                    .to_string(),
            });
        }
        if let Some(name) = present_column {
            if let Some(index) = spec.columns.iter().position(|column| column.name == name) {
                null_violations.push(index);
                not_null_rule_name.get_or_insert_with(|| rule.name.clone());
            }
        }
    }
    // A single-column CSV writes a null as a blank line, and the reader drops a blank line
    // that ends the file, so the null row would disappear instead of failing the rule.
    if !null_violations.is_empty() && spec.columns.len() == 1 {
        return Err(SyntheticDataError::UnsupportedRule {
            rule: not_null_rule_name.unwrap_or_default(),
            reason: "invalid mode cannot write a null cell into a single-column CSV: the null row would be a blank line, which the reader drops at end of file. Generate at least two columns (reference another column in the pipeline or use --schema) so the null is an empty field".to_string(),
        });
    }
    let mut upper_only_violations = Vec::new();
    for (index, column) in spec.columns.iter_mut().enumerate() {
        if let Some(range) = column.integer_range.as_mut() {
            if mode == SyntheticGenerationMode::Invalid
                && range.min == i64::MIN
                && range.max != i64::MAX
            {
                upper_only_violations.push((index, range.max.saturating_add(1).to_string()));
            }
            if range.min == i64::MIN && range.max == i64::MAX {
                range.min = DEFAULT_INT_MIN;
                range.max = DEFAULT_INT_MAX;
            } else if range.min == i64::MIN {
                range.min = range.max.saturating_sub(DEFAULT_INT_MAX - DEFAULT_INT_MIN);
            } else if range.max == i64::MAX {
                range.max = range.min.saturating_add(DEFAULT_INT_MAX - DEFAULT_INT_MIN);
            }
        }
        if let Some(range) = column.float_range.as_mut() {
            if mode == SyntheticGenerationMode::Invalid
                && range.min == f64::NEG_INFINITY
                && range.max != f64::INFINITY
            {
                upper_only_violations.push((index, format!("{:?}", range.max.next_up())));
            }
            if range.min == f64::NEG_INFINITY && range.max == f64::INFINITY {
                range.min = DEFAULT_FLOAT_MIN;
                range.max = DEFAULT_FLOAT_MAX;
            } else if range.min == f64::NEG_INFINITY {
                range.min = range.max - (DEFAULT_FLOAT_MAX - DEFAULT_FLOAT_MIN);
            } else if range.max == f64::INFINITY {
                range.max = range.min + (DEFAULT_FLOAT_MAX - DEFAULT_FLOAT_MIN);
            }
        }
    }
    // The executor parses enabled Skip rules, but discards their findings.
    // Do not impose their predicates on generated rows; reject malformed SQL.
    let parser = WhereClauseAdapter::new();
    for rule in pipeline
        .pipeline
        .iter()
        .flat_map(|node| node.validations.iter())
        .filter(|rule| rule.enabled && rule.mode == ValidationMode::Skip)
    {
        let expression =
            rule.expression
                .as_deref()
                .ok_or_else(|| SyntheticDataError::UnsupportedRule {
                    rule: rule.name.clone(),
                    reason: "missing expression".to_string(),
                })?;
        parser
            .validate(expression)
            .map_err(|error| SyntheticDataError::UnsupportedRule {
                rule: rule.name.clone(),
                reason: error.to_string(),
            })?;
    }
    let mut result = generate_synthetic_dataset(SyntheticGenerationRequest {
        spec: spec.clone(),
        seed,
        rows,
        mode,
    })?;
    if mode == SyntheticGenerationMode::Invalid {
        for row in &mut result.rows {
            for (index, invalid_value) in &upper_only_violations {
                row[*index].clone_from(invalid_value);
            }
            for index in &null_violations {
                row[*index].clear();
            }
        }
    }
    let active_rules = pipeline
        .pipeline
        .iter()
        .flat_map(|node| node.validations.iter())
        .filter(|rule| rule.enabled && rule.mode != ValidationMode::Skip)
        .collect::<Vec<_>>();
    if mode == SyntheticGenerationMode::Invalid && rows > 0 && active_rules.is_empty() {
        return Err(SyntheticDataError::UnsupportedRule {
            rule: "<pipeline>".to_string(),
            reason: "invalid mode requires at least one enabled, non-skip validation".to_string(),
        });
    }
    let csv = synthetic_dataset_to_csv(&spec, &result.rows)?;
    verify_generated_rules(pipeline, &csv.content, rows, &active_rules, mode)?;
    result.summary.warnings = warnings;
    Ok(SyntheticPipelineFixture {
        spec,
        generation: result,
        csv,
    })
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

    // Choose each numeric domain before strict integer bounds discard fractional
    // values. Keep the parsed rules for the subsequent constraint pass.
    let parsed_rules = facts
        .validations
        .iter()
        .map(|validation| {
            validation
                .expression
                .as_deref()
                .and_then(|expression| seaglass_sql::parse_sql(expression).ok())
        })
        .collect::<Vec<_>>();
    for parsed in parsed_rules.iter().flatten() {
        if is_supported_rule_expr(parsed.as_sqlparser_expr()) {
            select_numeric_domains(parsed.as_sqlparser_expr(), &mut specs);
        }
    }
    for (validation, parsed) in facts.validations.iter().zip(&parsed_rules) {
        apply_supported_validation_fact_constraints(
            validation,
            parsed.as_ref().map(|parsed| parsed.as_sqlparser_expr()),
            &mut specs,
            &mut warnings,
        );
    }
    // A `where_clause` does not constrain the generated values (the rule's expression
    // already holds on every row), but a column it compares with a number must be
    // generated as a number for the clause to evaluate.
    for scope in facts
        .validations
        .iter()
        .filter_map(|validation| validation.where_clause.as_deref())
        .filter_map(|scope| seaglass_sql::parse_sql(scope).ok())
    {
        type_scope_columns(scope.as_sqlparser_expr(), &mut specs);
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
            if validation.enabled && validation.mode != ValidationMode::Skip {
                validations.push(validation_fixture_fact_from_adapter(validation));
            }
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
    .with_where_clause(validation.scope().map(str::to_string))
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
/// Nonempty invalid generation fails if an integer range covers every `i64`.
pub fn generate_synthetic_dataset(
    request: SyntheticGenerationRequest,
) -> Result<SyntheticGenerationResult, SyntheticDataError> {
    let prepared_columns = prepare_columns(&request.spec)?;
    let mut rows = Vec::with_capacity(request.rows);
    for row_index in 0..request.rows {
        rows.push(generate_row(
            &prepared_columns,
            request.seed,
            row_index,
            request.mode,
        )?);
    }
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
) -> Result<Exported<Vec<u8>>, SyntheticDataError> {
    if let Some(index) =
        csv_escaped_header_collision(spec.columns.iter().map(|column| column.name.as_str()))
    {
        return Err(SyntheticDataError::CsvWrite {
            reason: format!("escaped header collision at column index {index}"),
        });
    }
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record(spec.columns.iter().map(|column| {
            match escape_csv_formula_field(&column.name) {
                Cow::Borrowed(text) => Cow::Borrowed(text.as_bytes()),
                Cow::Owned(text) => Cow::Owned(text.into_bytes()),
            }
        }))
        .map_err(csv_error)?;
    for row in rows {
        let fields = row.iter().enumerate().map(|(index, value)| {
            if spec.columns.get(index).is_some_and(|column| {
                matches!(
                    column.primitive_type,
                    SyntheticPrimitiveType::String | SyntheticPrimitiveType::Date
                )
            }) && !value.parse::<f64>().is_ok_and(f64::is_finite)
            {
                match escape_csv_formula_field(value) {
                    Cow::Borrowed(text) => Cow::Borrowed(text.as_bytes()),
                    Cow::Owned(text) => Cow::Owned(text.into_bytes()),
                }
            } else {
                Cow::Borrowed(value.as_bytes())
            }
        });
        writer.write_record(fields).map_err(csv_error)?;
    }
    let bytes = writer
        .into_inner()
        .map_err(|error| SyntheticDataError::CsvWrite {
            reason: error.to_string(),
        })?;
    Ok(Exported::csv(bytes, CsvFormulaPolicy::Escape))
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
    for text in [&validation.expression, &validation.where_clause] {
        if let Some(parsed) = text
            .as_deref()
            .and_then(|text| seaglass_sql::parse_sql(text).ok())
        {
            columns.extend(parsed.extract_columns());
        }
    }
}

fn apply_supported_validation_fact_constraints(
    validation: &SyntheticValidationFixtureFact,
    parsed: Option<&Expr>,
    columns: &mut [SyntheticColumnSpec],
    warnings: &mut Vec<SyntheticGenerationWarning>,
) {
    let result = parsed.ok_or(()).and_then(|expression| {
        let mut candidate = columns.to_vec();
        apply_rule_expr(expression, &mut candidate)?;
        columns.clone_from_slice(&candidate);
        Ok(())
    });
    if result.is_err() {
        warnings.push(SyntheticGenerationWarning {
            code: UNSUPPORTED_VALIDATION_WARNING_CODE.to_string(),
            message: format!(
                "validation '{}' uses constraints outside the supported synthetic-data subset",
                validation.name
            ),
            column: validation.column.clone(),
        });
    }
}

fn rule_column(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Identifier(identifier) => Some(&identifier.value),
        Expr::Nested(inner) => rule_column(inner),
        _ => None,
    }
}

/// Column behind a text predicate. The stdlib `V.one_of` and `V.not_null` read
/// the column as `CAST(col AS STRING)` so they also work on numeric columns; for a
/// generated string value that is the value itself. The verification pass still
/// evaluates the real expression on the serialized CSV.
fn rule_text_column(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Cast {
            expr,
            data_type: DataType::String(_) | DataType::Text | DataType::Varchar(_),
            ..
        } => rule_column(expr),
        Expr::Nested(inner) => rule_text_column(inner),
        other => rule_column(other),
    }
}

fn find_rule_column<'a>(
    columns: &'a mut [SyntheticColumnSpec],
    name: &str,
) -> Result<&'a mut SyntheticColumnSpec, ()> {
    columns
        .iter_mut()
        .find(|column| column.name == name)
        .ok_or(())
}

fn rule_literal(expr: &Expr) -> Option<&Value> {
    match expr {
        Expr::Value(value) => Some(value),
        Expr::Nested(inner) => rule_literal(inner),
        _ => None,
    }
}

/// Structural check distinguishes an impossible supported rule from a rule
/// outside the deliberately narrow SQL subset.
fn is_supported_rule_expr(expr: &Expr) -> bool {
    match expr {
        Expr::Nested(inner) => is_supported_rule_expr(inner),
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => is_supported_rule_expr(left) && is_supported_rule_expr(right),
        Expr::BinaryOp { left, op, right } => match rule_literal(right) {
            Some(Value::SingleQuotedString(text)) => {
                rule_text_column(left).is_some()
                    && (*op == BinaryOperator::Eq
                        || (*op == BinaryOperator::NotEq && text.is_empty()))
            }
            _ => {
                rule_column(left).is_some()
                    && numeric_text(right).is_some()
                    && matches!(
                        op,
                        BinaryOperator::Eq
                            | BinaryOperator::Gt
                            | BinaryOperator::GtEq
                            | BinaryOperator::Lt
                            | BinaryOperator::LtEq
                    )
            }
        },
        Expr::Between {
            expr,
            negated: false,
            low,
            high,
        } => {
            rule_column(expr).is_some()
                && numeric_text(low).is_some()
                && numeric_text(high).is_some()
        }
        Expr::InList {
            expr,
            list,
            negated: false,
        } => {
            rule_text_column(expr).is_some()
                && list
                    .iter()
                    .all(|item| matches!(rule_literal(item), Some(Value::SingleQuotedString(_))))
        }
        Expr::IsNotNull(inner) => rule_column(inner).is_some(),
        _ => false,
    }
}

fn select_numeric_domains(expr: &Expr, columns: &mut [SyntheticColumnSpec]) {
    match expr {
        Expr::Nested(inner) => select_numeric_domains(inner, columns),
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => {
            select_numeric_domains(left, columns);
            select_numeric_domains(right, columns);
        }
        Expr::BinaryOp { left, right, .. } if is_float_literal(right) => {
            if let Some(column) = rule_column(left)
                .and_then(|name| columns.iter_mut().find(|column| column.name == name))
            {
                column.primitive_type = SyntheticPrimitiveType::Float;
            }
        }
        Expr::Between {
            expr, low, high, ..
        } if is_float_literal(low) || is_float_literal(high) => {
            if let Some(column) = rule_column(expr)
                .and_then(|name| columns.iter_mut().find(|column| column.name == name))
            {
                column.primitive_type = SyntheticPrimitiveType::Float;
            }
        }
        _ => {}
    }
}

/// Give a column that no rule types, and that a `where_clause` compares with a
/// number anywhere in its AND/OR/NOT tree, the number's type and the default range.
fn type_scope_columns(expr: &Expr, columns: &mut [SyntheticColumnSpec]) {
    let (column, float) = match expr {
        Expr::Nested(inner)
        | Expr::UnaryOp {
            op: UnaryOperator::Not,
            expr: inner,
        } => return type_scope_columns(inner, columns),
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And | BinaryOperator::Or,
            right,
        } => {
            type_scope_columns(left, columns);
            return type_scope_columns(right, columns);
        }
        Expr::BinaryOp { left, right, .. } if numeric_text(right).is_some() => {
            (rule_column(left), is_float_literal(right))
        }
        Expr::Between {
            expr, low, high, ..
        } => (
            rule_column(expr),
            is_float_literal(low) || is_float_literal(high),
        ),
        _ => return,
    };
    if let Some(column) = column.and_then(|name| {
        columns.iter_mut().find(|column| {
            column.name == name
                && column.primitive_type == SyntheticPrimitiveType::String
                && column.enum_values.is_empty()
        })
    }) {
        column.primitive_type = if float {
            SyntheticPrimitiveType::Float
        } else {
            SyntheticPrimitiveType::Integer
        };
    }
}

fn is_float_literal(expr: &Expr) -> bool {
    match expr {
        Expr::Value(Value::Number(value, _)) => value.contains(['.', 'e', 'E']),
        Expr::UnaryOp {
            op: UnaryOperator::Minus,
            expr,
        }
        | Expr::Nested(expr) => is_float_literal(expr),
        _ => false,
    }
}

fn apply_rule_expr(expr: &Expr, columns: &mut [SyntheticColumnSpec]) -> Result<(), ()> {
    match expr {
        Expr::Nested(inner) => apply_rule_expr(inner, columns),
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => {
            apply_rule_expr(left, columns)?;
            apply_rule_expr(right, columns)
        }
        Expr::BinaryOp { left, op, right } => match rule_literal(right) {
            Some(Value::SingleQuotedString(value)) if *op == BinaryOperator::Eq => {
                let name = rule_text_column(left).ok_or(())?;
                constrain_enum(find_rule_column(columns, name)?, vec![value.clone()])
            }
            Some(Value::SingleQuotedString(value))
                if *op == BinaryOperator::NotEq && value.is_empty() =>
            {
                // A generated string is never empty and a pipeline column is never
                // null, so the column only has to exist; verification judges the rest.
                let name = rule_text_column(left).ok_or(())?;
                find_rule_column(columns, name).map(|_| ())
            }
            _ => {
                let name = rule_column(left).ok_or(())?;
                apply_numeric_rule(find_rule_column(columns, name)?, op, right)
            }
        },
        Expr::Between {
            expr,
            negated: false,
            low,
            high,
        } => {
            let name = rule_column(expr).ok_or(())?;
            let column = find_rule_column(columns, name)?;
            apply_numeric_rule(column, &BinaryOperator::GtEq, low)?;
            apply_numeric_rule(column, &BinaryOperator::LtEq, high)
        }
        Expr::InList {
            expr,
            list,
            negated: false,
        } => {
            let name = rule_text_column(expr).ok_or(())?;
            let values = list
                .iter()
                .map(|item| match rule_literal(item) {
                    Some(Value::SingleQuotedString(value)) => Ok(value.clone()),
                    _ => Err(()),
                })
                .collect::<Result<Vec<_>, _>>()?;
            let column = columns
                .iter_mut()
                .find(|column| column.name == name)
                .ok_or(())?;
            constrain_enum(column, values)
        }
        Expr::IsNotNull(inner) => {
            let name = rule_column(inner).ok_or(())?;
            let column = columns
                .iter_mut()
                .find(|column| column.name == name)
                .ok_or(())?;
            column.nullable = false;
            Ok(())
        }
        _ => Err(()),
    }
}

/// Functional core: the column a "value must be present" rule names.
///
/// Invalid mode violates such a rule by clearing the cell: a null fails both
/// `IS NOT NULL` and the non-empty checks (`col != ''`, `CAST(col AS STRING) != ''`)
/// that `V.not_null` emits.
fn present_value_rule_column(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Nested(inner) => present_value_rule_column(inner),
        // The stdlib `not_null` helper emits `col IS NOT NULL AND CAST(col AS STRING) != ''`,
        // so the presence check is one conjunct of an `AND`, not the whole expression.
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => present_value_rule_column(left).or_else(|| present_value_rule_column(right)),
        Expr::IsNotNull(inner) => rule_column(inner),
        Expr::BinaryOp {
            left,
            op: BinaryOperator::NotEq,
            right,
        } => match (rule_literal(right), rule_literal(left)) {
            (Some(Value::SingleQuotedString(value)), _) if value.is_empty() => {
                rule_text_column(left)
            }
            (_, Some(Value::SingleQuotedString(value))) if value.is_empty() => {
                rule_text_column(right)
            }
            _ => None,
        },
        _ => None,
    }
}

fn constrain_enum(column: &mut SyntheticColumnSpec, mut values: Vec<String>) -> Result<(), ()> {
    if values.is_empty() {
        return Err(());
    }
    // A numeric IN combined with bounds on the same column keeps the smaller set: the column
    // is emitted as text, but every retained value must satisfy the numeric bounds too.
    let had_numeric_bounds = column.integer_range.is_some() || column.float_range.is_some();
    if let Some(range) = column.integer_range {
        // `V.in_range` stringifies integer-valued float bounds, so the allowed set may hold
        // fractional text (1.5) that still lies inside the numeric interval.
        values.retain(|value| {
            value.parse::<f64>().is_ok_and(|number| {
                number >= range.min as f64 && number <= range.max as f64
            })
        });
    } else if let Some(range) = column.float_range {
        values.retain(|value| {
            value
                .parse::<f64>()
                .is_ok_and(|number| number >= range.min && number <= range.max)
        });
    }
    values.sort();
    values.dedup();
    if !column.enum_values.is_empty() {
        values.retain(|value| column.enum_values.contains(value));
    }
    if values.is_empty() {
        return Err(());
    }
    column.primitive_type = SyntheticPrimitiveType::String;
    column.integer_range = None;
    column.float_range = None;
    column.numeric_enum = column.numeric_enum || had_numeric_bounds;
    column.enum_values = values;
    Ok(())
}

fn numeric_text(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Value(Value::Number(value, _)) => Some(value.clone()),
        Expr::UnaryOp {
            op: UnaryOperator::Minus,
            expr,
        } => Some(format!("-{}", numeric_text(expr)?)),
        Expr::Nested(inner) => numeric_text(inner),
        _ => None,
    }
}

fn apply_numeric_rule(
    column: &mut SyntheticColumnSpec,
    operator: &BinaryOperator,
    rhs: &Expr,
) -> Result<(), ()> {
    let value = numeric_text(rhs).ok_or(())?;
    if !matches!(
        operator,
        BinaryOperator::Eq
            | BinaryOperator::Gt
            | BinaryOperator::GtEq
            | BinaryOperator::Lt
            | BinaryOperator::LtEq
    ) {
        return Err(());
    }
    if !column.enum_values.is_empty() {
        // The IN rule already selected the columns as text; keep only values that also
        // satisfy this numeric bound so the two rules intersect instead of contradicting.
        let literal = value.parse::<f64>().map_err(|_| ())?;
        column.enum_values.retain(|candidate| {
            candidate.parse::<f64>().is_ok_and(|number| match operator {
                BinaryOperator::Eq => number == literal,
                BinaryOperator::Gt => number > literal,
                BinaryOperator::GtEq => number >= literal,
                BinaryOperator::Lt => number < literal,
                BinaryOperator::LtEq => number <= literal,
                _ => false,
            })
        });
        if column.enum_values.is_empty() {
            return Err(());
        }
        column.numeric_enum = true;
        return Ok(());
    }
    if value.contains(['.', 'e', 'E']) || column.primitive_type == SyntheticPrimitiveType::Float {
        if column.integer_range.is_some() {
            return Err(());
        }
        let value = value.parse::<f64>().map_err(|_| ())?;
        if !value.is_finite() || value.abs() > 1.0e12 {
            return Err(());
        }
        let mut range = column.float_range.unwrap_or(SyntheticFloatRange {
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
        });
        match operator {
            BinaryOperator::Gt => range.min = range.min.max(value.next_up()),
            BinaryOperator::GtEq => range.min = range.min.max(value),
            BinaryOperator::Lt => range.max = range.max.min(value.next_down()),
            BinaryOperator::LtEq => range.max = range.max.min(value),
            BinaryOperator::Eq => {
                range.min = range.min.max(value);
                range.max = range.max.min(value);
            }
            _ => return Err(()),
        }
        if range.min > range.max {
            return Err(());
        }
        column.primitive_type = SyntheticPrimitiveType::Float;
        column.float_range = Some(range);
    } else {
        let value = value.parse::<i64>().map_err(|_| ())?;
        let mut range = column.integer_range.unwrap_or(SyntheticIntegerRange {
            min: i64::MIN,
            max: i64::MAX,
        });
        match operator {
            BinaryOperator::Gt => range.min = range.min.max(value.checked_add(1).ok_or(())?),
            BinaryOperator::GtEq => range.min = range.min.max(value),
            BinaryOperator::Lt => range.max = range.max.min(value.checked_sub(1).ok_or(())?),
            BinaryOperator::LtEq => range.max = range.max.min(value),
            BinaryOperator::Eq => {
                range.min = range.min.max(value);
                range.max = range.max.min(value);
            }
            _ => return Err(()),
        }
        if range.min > range.max {
            return Err(());
        }
        column.primitive_type = SyntheticPrimitiveType::Integer;
        column.integer_range = Some(range);
    }
    Ok(())
}
/// Functional core: explain a rule-evaluation failure when formula protection renamed a header.
///
/// The generated CSV escapes a header beginning with `=`, `+`, `-`, or `@` with an apostrophe,
/// so a rule that names the original column fails with Polars' bare `unable to find column`.
/// Name the rename and drop Polars' plan dump (it can quote data).
fn formula_renamed_header_reason(protected_headers: &[String], error: &str) -> String {
    if protected_headers.is_empty() {
        return error.to_string();
    }
    let cause = error
        .split("\n\nResolved plan until failure:")
        .next()
        .unwrap_or(error);
    let names = protected_headers
        .iter()
        .map(|name| format!("{name:?}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{cause}. CSV formula protection renamed header(s) {names} in the generated fixture; \
         a rule that names the original column cannot find it. Rename the column or avoid a \
         leading '=', '+', '-', or '@'"
    )
}

fn verify_generated_rules(
    pipeline: &Pipeline,
    csv: &[u8],
    rows: usize,
    rules: &[&Validation],
    mode: SyntheticGenerationMode,
) -> Result<(), SyntheticDataError> {
    if rows == 0 || rules.is_empty() {
        return Ok(());
    }
    // The generator always writes a header row. A headerless pipeline would read it as data,
    // so verification counted `rows + 1` and reported a row-level failure that named neither
    // setting. Name the setting instead.
    if !pipeline.io.has_header {
        return Err(SyntheticDataError::UnsupportedRule {
            rule: "<pipeline>".to_string(),
            reason: "generate-data writes a header row, but the pipeline sets io.has_header = false, \
                     so verification would read the header as data. Set has_header = true, or add \
                     the header by hand when the fixture has no enforced rules"
                .to_string(),
        });
    }
    let delimiter_byte = if pipeline.io.delimiter.is_empty() {
        b','
    } else {
        seaglass_data_io::formats::CsvDelimiter::from_string(&pipeline.io.delimiter)
            .map_err(|reason| SyntheticDataError::UnsupportedRule {
                rule: "<pipeline>".to_string(),
                reason,
            })?
            .as_byte()
    };
    if delimiter_byte == 0 {
        return Err(SyntheticDataError::UnsupportedRule {
            rule: "<pipeline>".to_string(),
            reason: "NUL is not a supported CSV delimiter".to_string(),
        });
    }
    let mut options = seaglass_data_io::delimited::defaults::csv_read_options()
        .with_has_header(pipeline.io.has_header);
    std::sync::Arc::make_mut(&mut options.parse_options).separator = delimiter_byte;
    let frame = options
        .into_reader_with_file_handle(std::io::Cursor::new(csv))
        .finish()
        .map_err(|error| SyntheticDataError::RuleCheck {
            row: 0,
            mode,
            rule: "<dataset>".to_string(),
            expectation: "evaluate",
            reason: error.to_string(),
        })?;
    if frame.height() != rows {
        return Err(SyntheticDataError::RuleCheck {
            row: 0,
            mode,
            rule: "<dataset>".to_string(),
            expectation: "evaluate",
            reason: format!(
                "CSV read-back produced {} rows; expected {rows}",
                frame.height()
            ),
        });
    }
    let parser = WhereClauseAdapter::new();
    let mut predicates = Vec::with_capacity(rules.len());
    for (index, rule) in rules.iter().enumerate() {
        let expression =
            rule.expression
                .as_deref()
                .ok_or_else(|| SyntheticDataError::UnsupportedRule {
                    rule: rule.name.clone(),
                    reason: "missing expression".to_string(),
                })?;
        let parse = |text: &str| {
            parser
                .parse_where_clause(text)
                .map_err(|error| SyntheticDataError::UnsupportedRule {
                    rule: rule.name.clone(),
                    reason: error.to_string(),
                })
        };
        let mut predicate = parse(expression)?;
        if let Some(scope) = rule.scope() {
            predicate = seaglass_sql::scoped_condition(predicate, parse(scope)?);
        }
        predicates.push(predicate.alias(format!("_synthetic_rule_{index}")));
    }
    let protected_headers: Vec<String> = frame
        .get_column_names()
        .iter()
        .filter(|name| name.starts_with('\''))
        .map(|name| name.to_string())
        .collect();
    let evaluated = frame
        .lazy()
        .select(predicates)
        .collect_in_memory()
        .map_err(|error| SyntheticDataError::RuleCheck {
            row: 0,
            mode,
            rule: "<pipeline>".to_string(),
            expectation: "evaluate",
            reason: formula_renamed_header_reason(&protected_headers, &error.to_string()),
        })?;
    let mut any_failed = vec![false; rows];
    for (index, rule) in rules.iter().enumerate() {
        let name = format!("_synthetic_rule_{index}");
        let values = evaluated
            .column(&name)
            .and_then(|column| column.bool())
            .map_err(|error| SyntheticDataError::RuleCheck {
                row: 0,
                mode,
                rule: rule.name.clone(),
                expectation: "evaluate",
                reason: error.to_string(),
            })?;
        for (row, passed) in values.iter().enumerate() {
            if passed != Some(true) {
                any_failed[row] = true;
                if mode != SyntheticGenerationMode::Invalid {
                    return Err(SyntheticDataError::RuleCheck {
                        row,
                        mode,
                        rule: rule.name.clone(),
                        expectation: "satisfy",
                        reason: "the compiled rule evaluated to false or null".to_string(),
                    });
                }
            }
        }
    }
    if mode == SyntheticGenerationMode::Invalid {
        for (row, failed) in any_failed.iter().enumerate() {
            if !failed {
                return Err(SyntheticDataError::RuleCheck {
                    row,
                    mode,
                    rule: rules
                        .first()
                        .map_or("<pipeline>", |rule| rule.name.as_str())
                        .to_string(),
                    expectation: "violate",
                    reason: if rules.iter().any(|rule| rule.scope().is_some()) {
                        "all compiled rules evaluated to true; a rule with a where_clause \
                         flags only the rows its where_clause selects"
                            .to_string()
                    } else {
                        "all compiled rules evaluated to true".to_string()
                    },
                });
            }
        }
    }
    Ok(())
}

struct GenerationColumn<'a> {
    spec: &'a SyntheticColumnSpec,
    date_days: Option<std::ops::RangeInclusive<i64>>,
}

fn prepare_columns(
    spec: &SyntheticDatasetSpec,
) -> Result<Vec<GenerationColumn<'_>>, SyntheticDataError> {
    if spec.columns.is_empty() {
        return Err(SyntheticDataError::EmptySpec);
    }
    if spec.name.trim().is_empty() {
        return Err(SyntheticDataError::EmptyDatasetName);
    }
    let mut columns = Vec::with_capacity(spec.columns.len());
    let mut seen_names = std::collections::BTreeSet::new();
    for column in &spec.columns {
        // An empty or whitespace-only header makes the published CSV unusable: the reader
        // trims it to an empty name and the next seaglass-cli run refuses its sink schema.
        if column.name.trim().is_empty() {
            return Err(SyntheticDataError::EmptyColumnName);
        }
        // The CSV reader refuses a file holding a NUL byte as binary, so a NUL in a header
        // or an emitted string enum would publish a fixture the next run cannot read.
        if column.name.contains('\0') {
            return Err(SyntheticDataError::NulInColumnName);
        }
        if column.enum_values.iter().any(|value| value.contains('\0')) {
            return Err(SyntheticDataError::NulInEnumValue);
        }
        // Two columns with one name would collide in the CSV header; refuse the spec instead
        // of failing later in the writer with an output-write error.
        if !seen_names.insert(column.name.as_str()) {
            return Err(SyntheticDataError::DuplicateColumn {
                column: column.name.clone(),
            });
        }
        // A range or enum on the wrong primitive type is ignored by the generator, which
        // would publish a fixture the document does not describe; refuse it like an unknown
        // field.
        let declared = column.primitive_type.as_str();
        for (field, expected, present) in [
            (
                "integer_range",
                "integer",
                column.integer_range.is_some()
                    && column.primitive_type != SyntheticPrimitiveType::Integer,
            ),
            (
                "float_range",
                "float",
                column.float_range.is_some()
                    && column.primitive_type != SyntheticPrimitiveType::Float,
            ),
            (
                "date_range",
                "date",
                column.date_range.is_some()
                    && column.primitive_type != SyntheticPrimitiveType::Date,
            ),
            (
                "enum_values",
                "string",
                !column.enum_values.is_empty()
                    && column.primitive_type != SyntheticPrimitiveType::String,
            ),
        ] {
            if present {
                return Err(SyntheticDataError::InapplicableConstraint {
                    column: column.name.clone(),
                    field,
                    primitive_type: declared,
                    expected,
                });
            }
        }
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
        let date_days = column
            .date_range
            .as_ref()
            .map(|range| parse_date_range(&column.name, range))
            .transpose()?;
        columns.push(GenerationColumn {
            spec: column,
            date_days,
        });
    }
    Ok(columns)
}

fn parse_date_range(
    column: &str,
    range: &SyntheticDateRange,
) -> Result<std::ops::RangeInclusive<i64>, SyntheticDataError> {
    let parse_bound = |bound: &'static str, value: &str| {
        epoch_day_from_date(value).ok_or_else(|| SyntheticDataError::InvalidDateBound {
            column: column.to_string(),
            bound,
            value: value.to_string(),
        })
    };
    let min = parse_bound("min", &range.min)?;
    let max = parse_bound("max", &range.max)?;
    if min > max {
        return Err(SyntheticDataError::InvalidRange {
            column: column.to_string(),
        });
    }
    Ok(min..=max)
}

fn generate_row(
    columns: &[GenerationColumn<'_>],
    seed: u64,
    row_index: usize,
    mode: SyntheticGenerationMode,
) -> Result<Vec<String>, SyntheticDataError> {
    let mut values = Vec::with_capacity(columns.len());
    for (column_index, column) in columns.iter().enumerate() {
        values.push(generate_value(column, seed, row_index, column_index, mode)?);
    }
    Ok(values)
}

fn generate_value(
    prepared: &GenerationColumn<'_>,
    seed: u64,
    row_index: usize,
    column_index: usize,
    mode: SyntheticGenerationMode,
) -> Result<String, SyntheticDataError> {
    let column = prepared.spec;
    if column.nullable && mode == SyntheticGenerationMode::Edge && row_index == 0 {
        return Ok(String::new());
    }
    Ok(match column.primitive_type {
        SyntheticPrimitiveType::String => {
            generate_string(column, seed, row_index, column_index, mode)
        }
        SyntheticPrimitiveType::Integer => {
            generate_integer(column, seed, row_index, column_index, mode)?.to_string()
        }
        SyntheticPrimitiveType::Float => {
            // Preserve f64 precision and float inference for integral values.
            format!(
                "{:?}",
                generate_float(column, seed, row_index, column_index, mode)
            )
        }
        SyntheticPrimitiveType::Boolean => {
            deterministic_bool(seed, row_index, column_index).to_string()
        }
        SyntheticPrimitiveType::Date => {
            generate_date(prepared, seed, row_index, column_index, mode)
        }
    })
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
            let numeric: Option<Vec<f64>> = column
                .enum_values
                .iter()
                .map(|value| value.parse::<f64>().ok())
                .collect();
            if let Some(numbers) = numeric.filter(|_| column.numeric_enum) {
                let max = numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let mut candidate = max + 1.0;
                let mut rendered = format!("{candidate}");
                while column.enum_values.contains(&rendered) {
                    candidate += 1.0;
                    rendered = format!("{candidate}");
                }
                return rendered;
            }
            let mut value = format!("invalid_{}_{}", column.name, row_index);
            while column.enum_values.contains(&value) {
                value.push('_');
            }
            return value;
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
) -> Result<i64, SyntheticDataError> {
    let range = column.integer_range.unwrap_or(SyntheticIntegerRange {
        min: DEFAULT_INT_MIN,
        max: DEFAULT_INT_MAX,
    });
    Ok(match mode {
        SyntheticGenerationMode::Invalid => range
            .min
            .checked_sub(1)
            .or_else(|| range.max.checked_add(1))
            .ok_or_else(|| SyntheticDataError::NoInvalidInteger {
                column: column.name.clone(),
            })?,
        SyntheticGenerationMode::Edge if row_index % 2 == 0 => range.min,
        SyntheticGenerationMode::Edge => range.max,
        SyntheticGenerationMode::Valid => {
            let span = (range.max as i128 - range.min as i128 + 1) as u128;
            let offset = u128::from(deterministic_u64(seed, row_index, column_index)) % span;
            (range.min as i128 + offset as i128) as i64
        }
    })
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
        SyntheticGenerationMode::Invalid => range.min.next_down(),
        SyntheticGenerationMode::Edge if row_index % 2 == 0 => range.min,
        SyntheticGenerationMode::Edge => range.max,
        SyntheticGenerationMode::Valid => {
            let unit = deterministic_unit(seed, row_index, column_index);
            let span = range.max - range.min;
            if span.is_finite() {
                range.min + span * unit
            } else {
                // Finite endpoints can still have an infinite difference.
                range.min * (1.0 - unit) + range.max * unit
            }
        }
    }
}

fn generate_date(
    column: &GenerationColumn<'_>,
    seed: u64,
    row_index: usize,
    column_index: usize,
    mode: SyntheticGenerationMode,
) -> String {
    if mode == SyntheticGenerationMode::Invalid {
        return "not-a-date".to_string();
    }
    let (min, max) = column
        .spec
        .date_range
        .as_ref()
        .map_or(("2020-01-01", "2024-12-31"), |range| {
            (range.min.as_str(), range.max.as_str())
        });
    if mode == SyntheticGenerationMode::Edge {
        return if row_index % 2 == 0 {
            min.to_string()
        } else {
            max.to_string()
        };
    }
    let (min_day, max_day) = column.date_days.as_ref().map_or(
        (
            DEFAULT_DATE_START_DAY,
            DEFAULT_DATE_START_DAY + DEFAULT_DATE_SPAN_DAYS as i64,
        ),
        |range| (*range.start(), *range.end()),
    );
    let span = min_day.abs_diff(max_day) + 1;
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
                    numeric_enum: false,
                },
                SyntheticColumnSpec {
                    name: "status".to_string(),
                    primitive_type: SyntheticPrimitiveType::String,
                    nullable: false,
                    integer_range: None,
                    float_range: None,
                    enum_values: vec!["new".to_string(), "paid".to_string()],
                    date_range: None,
                    numeric_enum: false,
                },
            ],
        )
    }

    #[test]
    fn a_duplicate_column_name_is_refused_before_writing() {
        // Two columns with one name used to reach the CSV writer and fail there as an
        // output-write error (exit 1) instead of a configuration error.
        let spec = SyntheticDatasetSpec::new(
            "dup",
            vec![
                SyntheticColumnSpec::string("a"),
                SyntheticColumnSpec::string("a"),
            ],
        );
        let error = generate_synthetic_dataset(SyntheticGenerationRequest {
            spec,
            seed: 1,
            rows: 1,
            mode: SyntheticGenerationMode::Valid,
        })
        .expect_err("duplicate names are refused");
        assert_eq!(
            error,
            SyntheticDataError::DuplicateColumn {
                column: "a".to_string()
            }
        );
        assert!(error.to_string().contains("defined more than once"), "{error}");
    }

    #[test]
    fn constraints_that_do_not_apply_to_the_primitive_type_are_refused() {
        // The generator ignores them, so the published fixture would not be the one the
        // document describes; the spec is refused like an unknown field.
        let mut integer = SyntheticColumnSpec {
            name: "n".to_string(),
            primitive_type: SyntheticPrimitiveType::Integer,
            nullable: false,
            integer_range: Some(SyntheticIntegerRange { min: 1, max: 2 }),
            float_range: None,
            enum_values: vec!["a".to_string()],
            date_range: None,
            numeric_enum: false,
        };
        let spec = SyntheticDatasetSpec::new("bad", vec![integer.clone()]);
        let error = generate_synthetic_dataset(SyntheticGenerationRequest {
            spec,
            seed: 1,
            rows: 1,
            mode: SyntheticGenerationMode::Valid,
        })
        .expect_err("enum_values on an integer column is refused");
        assert_eq!(
            error,
            SyntheticDataError::InapplicableConstraint {
                column: "n".to_string(),
                field: "enum_values",
                primitive_type: "integer",
                expected: "string",
            }
        );

        integer.enum_values.clear();
        let mut string = SyntheticColumnSpec::string("s");
        string.integer_range = Some(SyntheticIntegerRange { min: 1, max: 2 });
        let spec = SyntheticDatasetSpec::new("bad", vec![string]);
        let error = generate_synthetic_dataset(SyntheticGenerationRequest {
            spec,
            seed: 1,
            rows: 1,
            mode: SyntheticGenerationMode::Valid,
        })
        .expect_err("integer_range on a string column is refused");
        assert_eq!(
            error,
            SyntheticDataError::InapplicableConstraint {
                column: "s".to_string(),
                field: "integer_range",
                primitive_type: "string",
                expected: "integer",
            }
        );
    }

    #[test]
    fn a_misspelled_schema_field_is_refused() {
        // A typo used to be ignored, so the column fell back to the default range and the
        // published fixture was not the one the document described.
        let typo = r#"{
            "name": "orders",
            "columns": [{"name": "amount", "primitive_type": "integer", "integer_rnage": {"min": 1, "max": 2}}]
        }"#;
        let error = serde_json::from_str::<SyntheticDatasetSpec>(typo)
            .expect_err("an unknown column field is refused");
        assert!(error.to_string().contains("integer_rnage"), "{error}");

        let top_level = r#"{"name": "orders", "colums": [], "columns": []}"#;
        let error = serde_json::from_str::<SyntheticDatasetSpec>(top_level)
            .expect_err("an unknown dataset field is refused");
        assert!(error.to_string().contains("colums"), "{error}");

        let valid = r#"{
            "name": "orders",
            "columns": [{"name": "amount", "primitive_type": "integer", "integer_range": {"min": 1, "max": 2}}]
        }"#;
        let spec: SyntheticDatasetSpec = serde_json::from_str(valid).expect("a valid spec loads");
        assert_eq!(spec.columns[0].integer_range.expect("range").min, 1);
    }

    #[test]
    fn invalid_mode_writes_a_null_for_is_not_null_rules() {
        let pipeline_with_rule = |expression: &str, columns: usize| {
            let mut node = Node::new(("n").try_into().expect("valid fixture ID"), "N");
            if columns > 1 {
                node.transformations = vec![Transformation::new("UpperCase", "id", "")];
            }
            node.add_validation(Validation::new("r", expression, "bad"));
            Pipeline::with_nodes(vec![node])
        };

        // `IS NOT NULL`, the non-empty checks, and the conjunction `V.not_null` emits all
        // fail on a null.
        for expression in [
            "amount IS NOT NULL",
            "amount != ''",
            "CAST(amount AS STRING) != ''",
            "amount IS NOT NULL AND CAST(amount AS STRING) != ''",
        ] {
            let fixture = generate_synthetic_dataset_from_pipeline_adapter(
                &pipeline_with_rule(expression, 2),
                5,
                3,
                SyntheticGenerationMode::Invalid,
            )
            .expect("a two-column dataset can hold a null cell");
            let amount_index = fixture
                .spec
                .columns
                .iter()
                .position(|column| column.name == "amount")
                .expect("amount column");
            assert!(
                fixture
                    .generation
                    .rows
                    .iter()
                    .all(|row| row[amount_index].is_empty()),
                "{expression}: {:?}",
                fixture.generation.rows
            );
        }

        // A single-column CSV writes a null row as a blank line, which the reader drops at
        // the end of the file, so the rule would silently pass.
        for expression in [
            "amount IS NOT NULL",
            "amount IS NOT NULL AND CAST(amount AS STRING) != ''",
        ] {
            let error = generate_synthetic_dataset_from_pipeline_adapter(
                &pipeline_with_rule(expression, 1),
                5,
                3,
                SyntheticGenerationMode::Invalid,
            )
            .expect_err("a single-column null row cannot be represented");
            assert!(error.to_string().contains("single-column CSV"), "{expression}: {error}");
        }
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
    fn invalid_mode_violates_bounds_even_when_enum_markers_are_allowed() {
        let allowed = [
            "invalid_status_0",
            "invalid_status_0_",
            "invalid_status_0__",
            "invalid_status_1",
            "invalid_status_1_",
            "invalid_status_2",
            "paid",
            "",
        ];
        let mut spec = amount_spec();
        spec.columns[1].enum_values = allowed.iter().map(|value| (*value).to_string()).collect();
        let range = spec.columns[0].integer_range.expect("integer range");
        let result = generate_synthetic_dataset(SyntheticGenerationRequest {
            spec,
            seed: 7,
            rows: 4,
            mode: SyntheticGenerationMode::Invalid,
        })
        .expect("generation succeeds");

        for row in &result.rows {
            let amount = row[0].parse::<i64>().expect("integer sample");
            assert!(!(range.min..=range.max).contains(&amount));
            assert!(
                !allowed.contains(&row[1].as_str()),
                "invalid sample must not be an allowed enum value: {}",
                row[1]
            );
        }
    }

    #[test]
    fn invalid_integer_samples_stay_outside_representable_bounds_or_fail() {
        for range in [
            SyntheticIntegerRange {
                min: i64::MIN,
                max: i64::MIN,
            },
            SyntheticIntegerRange {
                min: i64::MAX,
                max: i64::MAX,
            },
            SyntheticIntegerRange {
                min: i64::MIN,
                max: i64::MAX - 1,
            },
            SyntheticIntegerRange {
                min: i64::MIN + 1,
                max: i64::MAX,
            },
            SyntheticIntegerRange {
                min: i64::MIN,
                max: i64::MAX,
            },
        ] {
            let mut spec = amount_spec();
            spec.columns.reverse();
            spec.columns[1].integer_range = Some(range);
            let result = generate_synthetic_dataset(SyntheticGenerationRequest {
                spec,
                seed: 42,
                rows: 2,
                mode: SyntheticGenerationMode::Invalid,
            });
            if range.min == i64::MIN && range.max == i64::MAX {
                assert_eq!(
                    result.expect_err("the full i64 domain has no invalid integer"),
                    SyntheticDataError::NoInvalidInteger {
                        column: "amount".to_string(),
                    }
                );
            } else {
                let result = result.expect("one side still has an invalid integer");
                for row in result.rows {
                    let value = row[1].parse::<i64>().expect("integer sample");
                    assert!(
                        !(range.min..=range.max).contains(&value),
                        "{value} must be outside {range:?}"
                    );
                }
            }
        }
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
    fn empty_dataset_name_is_rejected() {
        let request = SyntheticGenerationRequest {
            spec: SyntheticDatasetSpec::new(
                " ",
                vec![SyntheticColumnSpec::string("a")],
            ),
            seed: 1,
            rows: 1,
            mode: SyntheticGenerationMode::Valid,
        };

        let error = generate_synthetic_dataset(request).expect_err("empty dataset name rejects");

        assert_eq!(error, SyntheticDataError::EmptyDatasetName);
    }

    #[test]
    fn empty_or_whitespace_column_name_is_rejected() {
        for name in ["", " ", "  \t"] {
            let request = SyntheticGenerationRequest {
                spec: SyntheticDatasetSpec::new(
                    "empty-name",
                    vec![SyntheticColumnSpec::string(name)],
                ),
                seed: 1,
                rows: 1,
                mode: SyntheticGenerationMode::Valid,
            };

            let error = generate_synthetic_dataset(request).expect_err("blank name rejects");

            assert_eq!(error, SyntheticDataError::EmptyColumnName, "{name:?}");
        }
    }

    #[test]
    fn nul_in_column_name_or_enum_is_rejected() {
        for (column, expected) in [
            (
                SyntheticColumnSpec::string("a\0b"),
                SyntheticDataError::NulInColumnName,
            ),
            (
                SyntheticColumnSpec {
                    name: "s".to_string(),
                    enum_values: vec!["a\0b".to_string()],
                    ..SyntheticColumnSpec::string("s")
                },
                SyntheticDataError::NulInEnumValue,
            ),
        ] {
            let request = SyntheticGenerationRequest {
                spec: SyntheticDatasetSpec::new("nul", vec![column]),
                seed: 1,
                rows: 1,
                mode: SyntheticGenerationMode::Valid,
            };
            let error = generate_synthetic_dataset(request).expect_err("NUL rejects");
            assert_eq!(error, expected);
        }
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
                    numeric_enum: false,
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

    fn date_spec(min: &str, max: &str) -> SyntheticDatasetSpec {
        let mut column = SyntheticColumnSpec::string("event_date");
        column.primitive_type = SyntheticPrimitiveType::Date;
        column.date_range = Some(SyntheticDateRange {
            min: min.to_string(),
            max: max.to_string(),
        });
        SyntheticDatasetSpec::new("dates", vec![column])
    }

    #[test]
    fn malformed_date_bounds_reject_before_generation() {
        for (bound, min, max, value) in [
            ("min", "2024-02-30", "2024-03-02", "2024-02-30"),
            ("max", "2024-02-28", "not-a-date", "not-a-date"),
        ] {
            for mode in [
                SyntheticGenerationMode::Valid,
                SyntheticGenerationMode::Edge,
                SyntheticGenerationMode::Invalid,
            ] {
                for rows in [0, 2] {
                    let error = generate_synthetic_dataset(SyntheticGenerationRequest {
                        spec: date_spec(min, max),
                        seed: 42,
                        rows,
                        mode,
                    })
                    .expect_err("malformed date bound rejects");
                    assert_eq!(
                        error,
                        SyntheticDataError::InvalidDateBound {
                            column: "event_date".to_string(),
                            bound,
                            value: value.to_string(),
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn reversed_date_bounds_reject_before_generation() {
        for mode in [
            SyntheticGenerationMode::Valid,
            SyntheticGenerationMode::Edge,
            SyntheticGenerationMode::Invalid,
        ] {
            for rows in [0, 2] {
                let error = generate_synthetic_dataset(SyntheticGenerationRequest {
                    spec: date_spec("2024-03-02", "2024-02-28"),
                    seed: 42,
                    rows,
                    mode,
                })
                .expect_err("reversed date bounds reject");
                assert_eq!(
                    error,
                    SyntheticDataError::InvalidRange {
                        column: "event_date".to_string(),
                    }
                );
            }
        }
    }

    #[test]
    fn valid_float_generation_keeps_wide_range_values_finite_and_bounded() {
        let range = SyntheticFloatRange {
            min: -1.0e308,
            max: 1.0e308,
        };
        let spec = SyntheticDatasetSpec::new(
            "wide-float-bounds",
            vec![SyntheticColumnSpec {
                name: "amount".to_string(),
                primitive_type: SyntheticPrimitiveType::Float,
                nullable: false,
                integer_range: None,
                float_range: Some(range),
                enum_values: Vec::new(),
                date_range: None,
                numeric_enum: false,
            }],
        );
        let result = generate_synthetic_dataset(SyntheticGenerationRequest {
            spec,
            seed: 42,
            rows: 8,
            mode: SyntheticGenerationMode::Valid,
        })
        .expect("finite bounds admit valid generated floats");

        for row in result.rows {
            let value = row[0].parse::<f64>().expect("generated float parses");
            assert!(value.is_finite(), "generated nonfinite value: {value}");
            assert!(
                (range.min..=range.max).contains(&value),
                "generated value outside the requested range: {value}"
            );
        }
    }

    fn pipeline_with_float_rule(expression: &str) -> Pipeline {
        let mut node = Node::new(
            ("float-node").try_into().expect("valid fixture ID"),
            "Float",
        );
        node.add_validation(Validation::new("float-bounds", expression, "outside"));
        Pipeline::with_nodes(vec![node])
    }

    #[test]
    fn mixed_numeric_conjunctions_preserve_fractional_values_in_any_order() {
        for (lower, upper, expressions) in [
            (
                1.0,
                1.5,
                [
                    "amount > 1 AND amount < 1.5",
                    "(amount < 1.5) AND (amount > 1)",
                ],
            ),
            (
                -2.0,
                -1.5,
                [
                    "amount > -2 AND amount < -1.5",
                    "amount < -15e-1 AND amount > (-2)",
                ],
            ),
        ] {
            for mode in [
                SyntheticGenerationMode::Valid,
                SyntheticGenerationMode::Edge,
                SyntheticGenerationMode::Invalid,
            ] {
                let mut expected_csv = None;
                for expression in expressions {
                    let fixture = generate_synthetic_dataset_from_pipeline_adapter(
                        &pipeline_with_float_rule(expression),
                        42,
                        8,
                        mode,
                    )
                    .expect("compatible integer and float bounds have fractional solutions");
                    for row in &fixture.generation.rows {
                        let amount = row[0].parse::<f64>().expect("numeric sample");
                        assert_eq!(
                            amount > lower && amount < upper,
                            mode != SyntheticGenerationMode::Invalid,
                            "{expression} in {mode:?} generated {amount}"
                        );
                    }
                    if let Some(expected) = &expected_csv {
                        assert_eq!(&fixture.csv.content, expected);
                    } else {
                        expected_csv = Some(fixture.csv.content);
                    }
                }
            }
        }
    }

    #[test]
    fn mixed_numeric_rules_choose_one_domain_before_intersection() {
        let mut pipeline = pipeline_with_float_rule("amount > 1");
        pipeline.pipeline[0].add_validation(Validation::new("ceiling", "amount < 1.5", "outside"));
        for mode in [
            SyntheticGenerationMode::Valid,
            SyntheticGenerationMode::Edge,
            SyntheticGenerationMode::Invalid,
        ] {
            let first = generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 42, 4, mode)
                .expect("separate compatible numeric rules share a floating-point domain");
            assert_eq!(
                first.spec.columns[0].primitive_type,
                SyntheticPrimitiveType::Float
            );
            assert_eq!(first.spec.columns[0].integer_range, None);
            assert_eq!(
                first.spec.columns[0].float_range,
                Some(SyntheticFloatRange {
                    min: 1.0_f64.next_up(),
                    max: 1.5_f64.next_down()
                })
            );
            pipeline.pipeline[0].validations.reverse();
            let reversed = generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 42, 4, mode)
                .expect("reordering separate rules must preserve the numeric domain");
            assert_eq!(first.csv.content, reversed.csv.content);
            assert_eq!(first.spec, reversed.spec);
        }
    }

    #[test]
    fn ignored_fractional_rules_do_not_promote_integer_columns() {
        let mut pipeline = pipeline_with_float_rule("amount > 1 AND amount < 3");
        pipeline.pipeline[0].add_validation(
            Validation::new("skipped", "amount < 1.5", "outside").with_mode(ValidationMode::Skip),
        );
        let mut disabled = Validation::new("disabled", "amount > 2.5", "outside");
        disabled.enabled = false;
        pipeline.pipeline[0].add_validation(disabled);
        let fixture = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            42,
            4,
            SyntheticGenerationMode::Edge,
        )
        .expect("ignored float predicates do not constrain enabled integer rules");
        assert_eq!(
            fixture.spec.columns[0].primitive_type,
            SyntheticPrimitiveType::Integer
        );
        assert!(fixture.generation.rows.iter().all(|row| row[0] == "2"));
    }

    #[test]
    fn mixed_numeric_inference_still_rejects_contradictions_and_string_conflicts() {
        for expression in [
            "amount > 1 AND amount < 1.0",
            "amount < 1.0 AND amount > 1",
            "amount = 'paid' AND amount < 1.5",
            "amount < 1.5 AND amount = 'paid'",
        ] {
            let failure = generate_synthetic_dataset_from_pipeline_adapter(
                &pipeline_with_float_rule(expression),
                42,
                4,
                SyntheticGenerationMode::Valid,
            )
            .expect_err("numeric promotion cannot make conflicting constraints satisfiable");
            assert!(matches!(
                failure,
                SyntheticDataError::UnsatisfiableRule { .. }
            ));
        }
    }

    fn generated_invalid_float(range: SyntheticFloatRange) -> f64 {
        let spec = SyntheticDatasetSpec::new(
            "invalid-float-bounds",
            vec![SyntheticColumnSpec {
                name: "amount".to_string(),
                primitive_type: SyntheticPrimitiveType::Float,
                nullable: false,
                integer_range: None,
                float_range: Some(range),
                enum_values: Vec::new(),
                date_range: None,
                numeric_enum: false,
            }],
        );
        let result = generate_synthetic_dataset(SyntheticGenerationRequest {
            spec,
            seed: 42,
            rows: 1,
            mode: SyntheticGenerationMode::Invalid,
        })
        .expect("invalid float generation succeeds");
        result.rows[0][0].parse::<f64>().expect("float parses")
    }

    #[test]
    fn invalid_float_mode_violates_large_finite_ranges() {
        for range in [
            SyntheticFloatRange {
                min: 1.0e20,
                max: 2.0e20,
            },
            SyntheticFloatRange {
                min: -2.0e20,
                max: -1.0e20,
            },
        ] {
            let actual = generated_invalid_float(range);
            assert!(
                actual < range.min || actual > range.max,
                "invalid mode emitted an in-range float: {actual}"
            );
        }
    }

    #[test]
    fn invalid_float_mode_violates_full_finite_range() {
        let range = SyntheticFloatRange {
            min: -f64::MAX,
            max: f64::MAX,
        };
        let actual = generated_invalid_float(range);
        assert!(actual.is_infinite());
        assert!(actual < range.min || actual > range.max);
    }

    #[test]
    fn invalid_float_mode_violates_upper_only_rules() {
        let pipeline = pipeline_with_float_rule("amount <= 0.000123456789");
        let generated = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            42,
            1,
            SyntheticGenerationMode::Invalid,
        )
        .expect("upper-only invalid floats violate the compiled rule")
        .generation;
        let actual = generated.rows[0][0].parse::<f64>().expect("float parses");
        assert!(actual > 0.000_123_456_789);
    }

    #[test]
    fn float_precision_preserves_spec_bounds() {
        let range = SyntheticFloatRange {
            min: 0.000_001,
            max: 0.000_002,
        };
        let spec = SyntheticDatasetSpec::new(
            "precise-float-bounds",
            vec![SyntheticColumnSpec {
                name: "amount".to_string(),
                primitive_type: SyntheticPrimitiveType::Float,
                nullable: false,
                integer_range: None,
                float_range: Some(range),
                enum_values: Vec::new(),
                date_range: None,
                numeric_enum: false,
            }],
        );
        for mode in [
            SyntheticGenerationMode::Valid,
            SyntheticGenerationMode::Edge,
        ] {
            let result = generate_synthetic_dataset(SyntheticGenerationRequest {
                spec: spec.clone(),
                seed: 42,
                rows: 2,
                mode,
            })
            .expect("precise finite bounds admit generated floats");
            for row in [&result.rows[0], &result.rows[1]] {
                let value = row[0].parse::<f64>().expect("generated float parses");
                assert!(value.is_finite());
                assert!(
                    (range.min..=range.max).contains(&value),
                    "{value} in {mode:?}"
                );
            }
            if mode == SyntheticGenerationMode::Edge {
                let lower = result.rows[0][0]
                    .parse::<f64>()
                    .expect("lower bound parses");
                let upper = result.rows[1][0]
                    .parse::<f64>()
                    .expect("upper bound parses");
                assert_eq!(lower.to_bits(), range.min.to_bits());
                assert_eq!(upper.to_bits(), range.max.to_bits());
            }
        }
    }

    #[test]
    fn float_precision_preserves_pipeline_equality() {
        let pipeline = pipeline_with_float_rule("amount = 0.000123456789");
        let generated = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            42,
            1,
            SyntheticGenerationMode::Valid,
        )
        .expect("a representable fractional equality is satisfiable")
        .generation;
        let actual = generated.rows[0][0].parse::<f64>().expect("float parses");
        assert_eq!(actual.to_bits(), 0.000_123_456_789_f64.to_bits());
    }

    #[test]
    fn float_precision_preserves_strict_pipeline_interval() {
        let pipeline = pipeline_with_float_rule("amount > 1.0 AND amount < 1.0000000000000004");
        for mode in [
            SyntheticGenerationMode::Valid,
            SyntheticGenerationMode::Edge,
        ] {
            let generated =
                generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 42, 1, mode)
                    .expect("the strict interval contains one representable float")
                    .generation;
            let actual = generated.rows[0][0].parse::<f64>().expect("float parses");
            assert_eq!(actual.to_bits(), 1.0_f64.next_up().to_bits());
        }
    }

    #[test]
    fn float_precision_rejects_empty_representable_interval() {
        let pipeline = pipeline_with_float_rule("amount > 1.0 AND amount < 1.0000000000000002");
        let error = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            42,
            1,
            SyntheticGenerationMode::Valid,
        )
        .expect_err("no representable float lies strictly between adjacent bounds");
        assert!(matches!(
            error,
            SyntheticDataError::UnsatisfiableRule { .. }
        ));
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
        let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Filter");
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
        let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Regex");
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
        assert_eq!(bytes.csv_formula_policy, Some(CsvFormulaPolicy::Escape));
        let text = String::from_utf8(bytes.content).expect("utf8 csv");

        assert!(text.starts_with("amount,status\n"));
        assert!(text.contains("10,"));
        assert!(text.contains("12,"));
    }
    #[test]
    fn generated_csv_escapes_string_formulas_without_changing_numeric_negatives() {
        let mut spec = amount_spec();
        spec.columns.push(SyntheticColumnSpec {
            name: "event_date".to_string(),
            primitive_type: SyntheticPrimitiveType::Date,
            nullable: false,
            integer_range: None,
            float_range: None,
            enum_values: Vec::new(),
            date_range: None,
            numeric_enum: false,
        });
        let rows = vec![
            vec![
                "-3".to_string(),
                "=SUM(1,2)".to_string(),
                "+DATE(2024,1,1)".to_string(),
            ],
            vec![
                "4".to_string(),
                "\r@lookup".to_string(),
                "2024-01-02".to_string(),
            ],
            vec![
                "5".to_string(),
                "plain".to_string(),
                "2024-01-03".to_string(),
            ],
        ];
        let bytes = synthetic_dataset_to_csv(&spec, &rows).expect("CSV should serialize");
        assert_eq!(bytes.csv_formula_policy, Some(CsvFormulaPolicy::Escape));
        let decoded = csv::Reader::from_reader(bytes.content.as_slice())
            .records()
            .collect::<Result<Vec<_>, _>>()
            .expect("CSV should decode");
        assert_eq!(decoded[0].get(0), Some("-3"));
        assert_eq!(decoded[0].get(1), Some("'=SUM(1,2)"));
        assert_eq!(decoded[1].get(1), Some("'\r@lookup"));
        assert_eq!(decoded[0].get(2), Some("'+DATE(2024,1,1)"));
        assert_eq!(decoded[1].get(2), Some("2024-01-02"));
        assert_eq!(decoded[2].get(1), Some("plain"));
        assert_eq!(rows[0][1], "=SUM(1,2)", "source rows must stay unchanged");
    }
    #[test]
    fn generated_csv_hardens_untrusted_headers_without_changing_spec_or_numeric_values() {
        let spec = SyntheticDatasetSpec::new(
            "headers",
            vec![
                SyntheticColumnSpec::string("=name"),
                SyntheticColumnSpec::string(" \t+formula"),
                SyntheticColumnSpec::string("\r@lookup"),
                SyntheticColumnSpec {
                    primitive_type: SyntheticPrimitiveType::Integer,
                    ..SyntheticColumnSpec::string("-amount")
                },
            ],
        );
        let rows = vec![vec![
            "ok".to_string(),
            "safe".to_string(),
            "-3".to_string(),
            "ok".to_string(),
        ]];
        let export = synthetic_dataset_to_csv(&spec, &rows).expect("CSV");
        let mut reader = csv::Reader::from_reader(export.content.as_slice());
        assert_eq!(
            reader.headers().expect("decoded headers"),
            &csv::StringRecord::from(vec!["'\r@lookup", "' \t+formula", "'-amount", "'=name",])
        );
        let row = reader.records().next().expect("row").expect("decoded row");
        assert_eq!(row.get(2), Some("-3"));
        assert_eq!(spec.columns[0].name, "\r@lookup");
        let ambiguous = SyntheticDatasetSpec::new(
            "ambiguous",
            vec![
                SyntheticColumnSpec::string("=secret"),
                SyntheticColumnSpec::string("'=secret"),
            ],
        );
        let error = synthetic_dataset_to_csv(&ambiguous, &[])
            .expect_err("ambiguous headers cannot be emitted");
        assert!(error.to_string().contains("collision"));
        assert!(!error.to_string().contains("secret"));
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
                    numeric_enum: false,
                },
                SyntheticColumnSpec {
                    name: "ratio".to_string(),
                    primitive_type: SyntheticPrimitiveType::Float,
                    nullable: false,
                    integer_range: None,
                    float_range: Some(SyntheticFloatRange { min: 1.5, max: 2.5 }),
                    enum_values: Vec::new(),
                    date_range: None,
                    numeric_enum: false,
                },
                SyntheticColumnSpec {
                    name: "flag".to_string(),
                    primitive_type: SyntheticPrimitiveType::Boolean,
                    nullable: false,
                    integer_range: None,
                    float_range: None,
                    enum_values: Vec::new(),
                    date_range: None,
                    numeric_enum: false,
                },
                SyntheticColumnSpec {
                    name: "status".to_string(),
                    primitive_type: SyntheticPrimitiveType::String,
                    nullable: false,
                    integer_range: None,
                    float_range: None,
                    enum_values: vec!["new".to_string(), "paid".to_string()],
                    date_range: None,
                    numeric_enum: false,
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
                    numeric_enum: false,
                },
                SyntheticColumnSpec {
                    name: "optional_note".to_string(),
                    primitive_type: SyntheticPrimitiveType::String,
                    nullable: true,
                    integer_range: None,
                    float_range: None,
                    enum_values: Vec::new(),
                    date_range: None,
                    numeric_enum: false,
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
        assert!(matches!(first.rows[0][5].as_str(), "new" | "paid"));
    }

    #[test]
    fn unsupported_semantic_families_report_diagnostics() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "JoinAggregateSql",
        );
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
    #[test]
    fn pipeline_rules_generate_strict_boundary_and_deliberate_violations() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        node.add_validation(Validation::new(
            "bounded",
            "amount > 10 AND amount < 12",
            "outside",
        ));
        node.add_validation(Validation::new(
            "status",
            "status IN ('new', 'paid')",
            "outside",
        ));
        let pipeline = Pipeline::with_nodes(vec![node]);
        let SyntheticPipelineFixture {
            spec,
            generation: valid,
            ..
        } = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            42,
            5,
            SyntheticGenerationMode::Valid,
        )
        .expect("strict constraints are satisfiable");
        assert_eq!(
            valid
                .rows
                .iter()
                .map(|row| row[0].as_str())
                .collect::<Vec<_>>(),
            vec!["11"; 5]
        );
        assert!(
            valid
                .rows
                .iter()
                .all(|row| row[1] == "new" || row[1] == "paid")
        );
        let invalid = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            42,
            3,
            SyntheticGenerationMode::Invalid,
        )
        .expect("invalid rows violate the compiled rules")
        .generation;
        assert_eq!(
            invalid
                .rows
                .iter()
                .map(|row| row[0].as_str())
                .collect::<Vec<_>>(),
            vec!["10"; 3]
        );
        assert_eq!(
            spec.columns[0].integer_range,
            Some(SyntheticIntegerRange { min: 11, max: 11 })
        );
    }

    #[test]
    fn unsupported_rule_does_not_silently_apply_its_supported_prefix() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        node.add_validation(Validation::new(
            "mixed",
            "amount >= 10 OR status LIKE 'A%'",
            "outside",
        ));
        let pipeline = Pipeline::with_nodes(vec![node]);
        assert!(matches!(
            generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 1, 2, SyntheticGenerationMode::Valid),
            Err(SyntheticDataError::UnsupportedRule { rule, .. }) if rule == "mixed"
        ));
    }

    fn node_with_rules(rules: &[(&str, &str)]) -> Node {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        for (name, expression) in rules {
            node.add_validation(Validation::new(name, expression, "outside"));
        }
        node
    }

    #[test]
    fn stdlib_helper_predicates_generate_rows_that_satisfy_and_violate_them() {
        // The expressions V.not_null, V.in_range, and V.one_of emit.
        let pipeline = Pipeline::with_nodes(vec![node_with_rules(&[
            (
                "not_null_name",
                "name IS NOT NULL AND CAST(name AS STRING) != ''",
            ),
            ("range_age", "age BETWEEN 18 AND 20"),
            ("one_of_status", "CAST(status AS STRING) IN ('new', 'paid')"),
        ])]);

        let valid = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            5,
            6,
            SyntheticGenerationMode::Valid,
        )
        .expect("helper predicates are inside the supported subset")
        .generation;
        // Columns are ordered by name: age, name, status.
        for row in &valid.rows {
            let age = row[0].parse::<i64>().expect("age is an integer");
            assert!((18..=20).contains(&age), "age outside the range: {row:?}");
            assert!(!row[1].is_empty(), "name must not be empty: {row:?}");
            assert!(
                matches!(row[2].as_str(), "new" | "paid"),
                "status outside the set: {row:?}"
            );
        }

        let invalid = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            5,
            6,
            SyntheticGenerationMode::Invalid,
        )
        .expect("range and set rules can be violated")
        .generation;
        for row in &invalid.rows {
            let age = row[0].parse::<i64>().expect("age is an integer");
            assert!(!(18..=20).contains(&age), "age should violate: {row:?}");
            assert!(
                !matches!(row[2].as_str(), "new" | "paid"),
                "status should violate: {row:?}"
            );
        }
    }

    #[test]
    fn between_with_a_fractional_bound_selects_the_float_domain() {
        let pipeline = Pipeline::with_nodes(vec![node_with_rules(&[(
            "range_ratio",
            "ratio BETWEEN 0.25 AND 1",
        )])]);

        let fixture = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            3,
            4,
            SyntheticGenerationMode::Valid,
        )
        .expect("a fractional lower bound makes the column a float");

        assert_eq!(
            fixture.spec.columns[0].primitive_type,
            SyntheticPrimitiveType::Float
        );
        for row in &fixture.generation.rows {
            let ratio = row[0].parse::<f64>().expect("ratio is a float");
            assert!((0.25..=1.0).contains(&ratio), "ratio outside: {row:?}");
        }
    }

    #[test]
    fn near_miss_helper_forms_stay_unsupported_or_unsatisfiable() {
        for (expression, unsatisfiable) in [
            ("age NOT BETWEEN 1 AND 5", false),
            ("age BETWEEN 1 AND limit", false),
            ("CAST(age AS INTEGER) IN ('1')", false),
            ("CAST(age AS STRING) > 5", false),
            ("age BETWEEN 5 AND 1", true),
        ] {
            let pipeline = Pipeline::with_nodes(vec![node_with_rules(&[("rule", expression)])]);

            let result = generate_synthetic_dataset_from_pipeline_adapter(
                &pipeline,
                1,
                2,
                SyntheticGenerationMode::Valid,
            );

            let rejected_as_expected = if unsatisfiable {
                matches!(result, Err(SyntheticDataError::UnsatisfiableRule { .. }))
            } else {
                matches!(result, Err(SyntheticDataError::UnsupportedRule { .. }))
            };
            assert!(rejected_as_expected, "{expression}: {result:?}");
        }
    }

    #[test]
    fn negative_only_and_fractional_strict_bounds_preserve_rule_semantics() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        node.add_validation(Validation::new("negative", "amount <= -5", "outside"));
        node.add_validation(Validation::new(
            "fraction",
            "ratio > 0.0001 AND ratio < 0.003",
            "outside",
        ));
        let pipeline = Pipeline::with_nodes(vec![node]);
        let generated = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            9,
            4,
            SyntheticGenerationMode::Edge,
        )
        .expect("negative and precision-sensitive bounds are satisfiable")
        .generation;
        assert!(
            generated
                .rows
                .iter()
                .all(|row| row[0].parse::<i64>().unwrap() <= -5)
        );
        assert!(generated.rows.iter().all(|row| {
            let ratio = row[1].parse::<f64>().unwrap();
            ratio > 0.0001 && ratio < 0.003
        }));
    }

    #[test]
    fn upper_bound_only_invalid_rows_violate_the_rule_without_other_predicates() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        node.add_validation(Validation::new(
            "negative maximum",
            "amount <= -5",
            "outside",
        ));
        let pipeline = Pipeline::with_nodes(vec![node]);
        let valid = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            19,
            4,
            SyntheticGenerationMode::Edge,
        )
        .expect("upper bound has valid negative values")
        .generation;
        assert!(
            valid
                .rows
                .iter()
                .all(|row| row[0].parse::<i64>().unwrap() <= -5)
        );
        let invalid = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            19,
            4,
            SyntheticGenerationMode::Invalid,
        )
        .expect("invalid rows must fail the only enabled rule")
        .generation;
        assert!(
            invalid
                .rows
                .iter()
                .all(|row| row[0].parse::<i64>().unwrap() > -5)
        );
    }

    #[test]
    fn disabled_and_skip_rules_do_not_constrain_inference() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        let mut disabled = Validation::new("disabled", "amount > 10000", "outside");
        disabled.enabled = false;
        node.add_validation(disabled);
        node.add_validation(
            Validation::new("skipped", "amount < -10000", "outside")
                .with_mode(ValidationMode::Skip),
        );
        node.add_validation(Validation::new(
            "reported",
            "amount > 2 AND amount < 5",
            "outside",
        ));
        let generated = generate_synthetic_dataset_from_pipeline_adapter(
            &Pipeline::with_nodes(vec![node]),
            3,
            5,
            SyntheticGenerationMode::Valid,
        )
        .expect("only reported enabled rule constrains rows")
        .generation;
        assert!(
            generated
                .rows
                .iter()
                .all(|row| row[0] == "3" || row[0] == "4")
        );
    }
    #[test]
    fn enabled_skip_rule_still_rejects_malformed_expression() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        node.add_validation(
            Validation::new("bad skip", "amount >>> 10", "outside").with_mode(ValidationMode::Skip),
        );
        let failure = generate_synthetic_dataset_from_pipeline_adapter(
            &Pipeline::with_nodes(vec![node]),
            0,
            1,
            SyntheticGenerationMode::Valid,
        )
        .expect_err("executor parses enabled Skip rules before discarding findings");
        assert!(matches!(
            failure, SyntheticDataError::UnsupportedRule { rule, .. } if rule == "bad skip"
        ));
    }

    #[test]
    fn contradictory_rules_fail_closed_with_rule_identity() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        node.add_validation(Validation::new("floor", "amount > 10", "outside"));
        node.add_validation(Validation::new("ceiling", "amount < 11", "outside"));
        let failure = generate_synthetic_dataset_from_pipeline_adapter(
            &Pipeline::with_nodes(vec![node]),
            1,
            3,
            SyntheticGenerationMode::Valid,
        )
        .expect_err("there is no integer between 10 and 11");
        assert!(matches!(
            failure,
            SyntheticDataError::UnsatisfiableRule { rule, mode: SyntheticGenerationMode::Valid }
                if rule == "ceiling" || rule == "floor"
        ));
    }

    #[test]
    fn extreme_integer_bounds_do_not_overflow_or_saturate_invalid_rows() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        node.add_validation(Validation::new(
            "maximum",
            "amount > 9223372036854775806",
            "outside",
        ));
        let pipeline = Pipeline::with_nodes(vec![node]);
        let valid = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            7,
            3,
            SyntheticGenerationMode::Valid,
        )
        .expect("maximum i64 is a valid generated value")
        .generation;
        assert!(valid.rows.iter().all(|row| row[0] == i64::MAX.to_string()));
        let invalid = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            7,
            3,
            SyntheticGenerationMode::Invalid,
        )
        .expect("maximum-only rule can be violated")
        .generation;
        assert!(
            invalid
                .rows
                .iter()
                .all(|row| row[0] == (i64::MAX - 1).to_string())
        );
    }

    #[test]
    fn active_flag_does_not_override_enabled_rule_execution() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        let mut rule = Validation::new("reporting", "amount > 9 AND amount < 12", "outside");
        rule.active = false;
        node.add_validation(rule);
        let result = generate_synthetic_dataset_from_pipeline_adapter(
            &Pipeline::with_nodes(vec![node]),
            2,
            4,
            SyntheticGenerationMode::Valid,
        )
        .expect("executor applies enabled validations regardless of active flag")
        .generation;
        assert!(
            result
                .rows
                .iter()
                .all(|row| row[0] == "10" || row[0] == "11")
        );
    }

    #[test]
    fn scoped_rules_generate_their_where_clause_columns() {
        // The generator left a rule's `where_clause` columns out of the CSV, so the
        // pipeline failed on its "valid" rows with `unable to find column "age"`.
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        let mut rule = Validation::new("score_range", "score BETWEEN 0 AND 10", "outside");
        rule.where_clause = Some("age > 18 OR kind = 'adult'".to_string());
        node.add_validation(rule);
        let pipeline = Pipeline::with_nodes(vec![node]);

        let fixture = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            3,
            6,
            SyntheticGenerationMode::Valid,
        )
        .expect("a scoped rule's expression holds on every generated row");
        let names = fixture
            .spec
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["age", "kind", "score"]);
        for row in &fixture.generation.rows {
            row[0]
                .parse::<i64>()
                .expect("the clause compares age with a number, so age is generated as one");
            let score = row[2].parse::<i64>().expect("score is an integer");
            assert!((0..=10).contains(&score), "{row:?}");
        }

        let failure = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            3,
            6,
            SyntheticGenerationMode::Invalid,
        )
        .expect_err("a violation on a row the where_clause does not select is no violation");
        assert!(
            matches!(
                failure,
                SyntheticDataError::RuleCheck { expectation: "violate", ref reason, .. }
                    if reason.contains("where_clause")
            ),
            "{failure}"
        );
    }

    #[test]
    fn verification_checks_a_rule_only_where_its_where_clause_holds() {
        let mut rule = Validation::new("score_range", "score BETWEEN 0 AND 10", "outside");
        rule.where_clause = Some("age > 18".to_string());
        let pipeline = Pipeline::with_nodes(Vec::new());
        let rules = [&rule];

        verify_generated_rules(
            &pipeline,
            b"age,score\n10,99\n30,5\n",
            2,
            &rules,
            SyntheticGenerationMode::Valid,
        )
        .expect("the out-of-range score is on a row the where_clause does not select");
        let failure = verify_generated_rules(
            &pipeline,
            b"age,score\n10,5\n30,99\n",
            2,
            &rules,
            SyntheticGenerationMode::Valid,
        )
        .expect_err("a selected row must satisfy the rule");
        assert!(
            matches!(
                failure,
                SyntheticDataError::RuleCheck {
                    row: 1,
                    expectation: "satisfy",
                    ..
                }
            ),
            "{failure}"
        );
    }
    #[test]
    fn not_null_only_invalid_mode_rejects_unrepresentable_csv_null() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Validated",
        );
        node.add_validation(Validation::new("required", "name IS NOT NULL", "outside"));
        let pipeline = Pipeline::with_nodes(vec![node]);
        let valid = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            6,
            2,
            SyntheticGenerationMode::Valid,
        )
        .expect("required values are populated")
        .generation;
        assert!(valid.rows.iter().all(|row| !row[0].is_empty()));
        let failure = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            6,
            2,
            SyntheticGenerationMode::Invalid,
        )
        .expect_err("a single-column null row would be a blank line the reader drops");
        assert!(matches!(
            failure,
            SyntheticDataError::UnsupportedRule { ref rule, .. } if rule == "required"
        ));
        assert!(
            failure.to_string().contains("single-column CSV"),
            "{failure}"
        );
    }

    fn pipeline_with_status_rule(expression: &str) -> Pipeline {
        let mut node = Node::new(
            ("status-node").try_into().expect("valid fixture ID"),
            "Status",
        );
        node.add_validation(Validation::new("status", expression, "outside"));
        Pipeline::with_nodes(vec![node])
    }

    #[test]
    fn pipeline_csv_inference_rejects_boolean_string_literals() {
        // CSV inference turns an uppercase `TRUE`/`FALSE` into a Boolean column, and the
        // rule compares it with a text literal, so the generated rows cannot satisfy it.
        // Lowercase spellings stay text and satisfy their rule (see the stable-literal test).
        for value in ["TRUE", "FALSE"] {
            let pipeline = pipeline_with_status_rule(&format!("status = '{value}'"));
            for mode in [
                SyntheticGenerationMode::Valid,
                SyntheticGenerationMode::Edge,
            ] {
                let failure =
                    generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 42, 4, mode)
                        .expect_err("CSV inference changes the enforced boolean literal");
                assert!(
                    matches!(
                        failure,
                        SyntheticDataError::RuleCheck { mode: reported_mode, .. }
                            if reported_mode == mode
                    ),
                    "literal {value:?} in {mode:?}: {failure}"
                );
            }
        }
    }

    #[test]
    fn pipeline_csv_inference_accepts_stable_string_literals() {
        // Numeric-looking literals are written unquoted, read back as numbers, and still
        // satisfy their rule because the SQL translator compares a numeric column with a
        // numeric text literal, matching SQL.
        for value in [
            "paid",
            "true",
            "false",
            "0",
            "1",
            "1000",
            "1.5",
            "001",
            "1.0",
            "1e3",
            "NaN",
            "inf",
            "123456789012345678901234567890",
        ] {
            let pipeline = pipeline_with_status_rule(&format!("status = '{value}'"));
            for mode in [
                SyntheticGenerationMode::Valid,
                SyntheticGenerationMode::Edge,
            ] {
                let fixture =
                    generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 42, 4, mode)
                        .expect("native inference preserves the rule's comparison semantics");
                let records = csv::Reader::from_reader(fixture.csv.content.as_slice())
                    .records()
                    .collect::<Result<Vec<_>, _>>()
                    .expect("CSV records");
                assert_eq!(records.len(), 4);
                assert!(records.iter().all(|record| record.get(0) == Some(value)));
            }
        }
    }

    #[test]
    fn pipeline_csv_inference_preserves_heterogeneous_in_literals() {
        let allowed = ["001", "TRUE", "1.0", "1e3", "NaN", "inf", "paid"];
        let pipeline = pipeline_with_status_rule(
            "status IN ('001', 'TRUE', '1.0', '1e3', 'NaN', 'inf', 'paid')",
        );
        for mode in [
            SyntheticGenerationMode::Valid,
            SyntheticGenerationMode::Edge,
        ] {
            let fixture = generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 42, 32, mode)
                .expect("mixed text keeps CSV inference from normalizing numeric literals");
            let records = csv::Reader::from_reader(fixture.csv.content.as_slice())
                .records()
                .collect::<Result<Vec<_>, _>>()
                .expect("CSV records");
            assert_eq!(records.len(), 32);
            assert!(
                records
                    .iter()
                    .all(|record| allowed.contains(&record.get(0).expect("status value")))
            );
        }
    }

    #[test]
    fn pipeline_csv_readback_rejects_native_header_and_delimiter_mismatches() {
        for mode in [
            SyntheticGenerationMode::Valid,
            SyntheticGenerationMode::Edge,
            SyntheticGenerationMode::Invalid,
        ] {
            let mut headerless = pipeline_with_status_rule("status = 'paid'");
            headerless.io.has_header = false;
            let failure =
                generate_synthetic_dataset_from_pipeline_adapter(&headerless, 42, 4, mode)
                    .expect_err("native headerless reading includes the emitted header as data");
            assert!(
                matches!(&failure, SyntheticDataError::UnsupportedRule { reason, .. }
                    if reason.contains("io.has_header = false")),
                "{failure:?}"
            );

            let mut wrong_delimiter = pipeline_with_status_rule("amount > 10 AND status = 'paid'");
            wrong_delimiter.io.delimiter = "semicolon".to_string();
            let failure =
                generate_synthetic_dataset_from_pipeline_adapter(&wrong_delimiter, 42, 4, mode)
                    .expect_err("native semicolon reading cannot resolve comma-separated columns");
            assert!(matches!(failure, SyntheticDataError::RuleCheck { .. }));
        }
    }

    #[test]
    fn pipeline_csv_readback_rejects_unsupported_native_delimiters() {
        for delimiter in ["\0", "\"", "'", "\n", "\r", "not-a-delimiter"] {
            let mut pipeline = pipeline_with_status_rule("status = 'paid'");
            pipeline.io.delimiter = delimiter.to_string();
            let failure = generate_synthetic_dataset_from_pipeline_adapter(
                &pipeline,
                42,
                4,
                SyntheticGenerationMode::Valid,
            )
            .expect_err("native CSV reading cannot use this delimiter");
            assert!(matches!(
                failure,
                SyntheticDataError::UnsupportedRule { .. }
            ));
        }
    }

    #[test]
    fn pipeline_csv_readback_keeps_zero_row_and_unenforced_rule_behavior() {
        let mut pipeline = pipeline_with_status_rule("status = '001'");
        pipeline.io.has_header = false;
        pipeline.io.delimiter = "\0".to_string();
        for mode in [
            SyntheticGenerationMode::Valid,
            SyntheticGenerationMode::Edge,
            SyntheticGenerationMode::Invalid,
        ] {
            let fixture = generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 42, 0, mode)
                .expect("zero rows have no rule outcomes to verify");
            assert!(fixture.generation.rows.is_empty());
            assert_eq!(fixture.csv.content.as_slice(), b"status\n");
        }

        pipeline.pipeline[0].validations[0].enabled = false;
        let fixture = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            42,
            4,
            SyntheticGenerationMode::Valid,
        )
        .expect("unenforced rules do not require CSV rule verification");
        let records = csv::Reader::from_reader(fixture.csv.content.as_slice())
            .records()
            .collect::<Result<Vec<_>, _>>()
            .expect("CSV records");
        assert_eq!(records.len(), 4);
        assert!(records.iter().all(|record| record.get(0) != Some("001")));
    }

    #[test]
    fn pipeline_csv_rule_check_uses_formula_protected_values() {
        for value in ["=paid", "+paid", "-paid", "@paid", " \t=paid", "\r@paid"] {
            let mut node = Node::new(
                ("node_1").try_into().expect("valid fixture ID"),
                "CSV formula policy",
            );
            let expression = format!("status = '{value}'");
            node.add_validation(Validation::new("protected value", &expression, "outside"));
            let pipeline = Pipeline::with_nodes(vec![node]);
            for mode in [
                SyntheticGenerationMode::Valid,
                SyntheticGenerationMode::Edge,
            ] {
                let failure =
                    generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 42, 2, mode)
                        .expect_err("CSV formula escaping changes the enforced literal");
                assert!(matches!(
                    failure,
                    SyntheticDataError::RuleCheck {
                        mode: reported_mode,
                        expectation: "satisfy",
                        rule,
                        ..
                    } if reported_mode == mode && rule == "protected value"
                ));
            }

            let fixture = generate_synthetic_dataset_from_pipeline_adapter(
                &pipeline,
                42,
                2,
                SyntheticGenerationMode::Invalid,
            )
            .expect("invalid fixtures can still violate the protected literal");
            let records = csv::Reader::from_reader(fixture.csv.content.as_slice())
                .records()
                .collect::<Result<Vec<_>, _>>()
                .expect("CSV records");
            assert_eq!(records.len(), 2);
            for record in records {
                assert_ne!(record.get(0).expect("status value"), value);
            }
        }
    }

    #[test]
    fn numeric_enum_negatives_keep_their_sign_in_valid_and_edge_modes() {
        let mut node = Node::new(
            ("node_neg").try_into().expect("valid fixture ID"),
            "Negative set",
        );
        node.add_validation(Validation::new(
            "choice",
            "CAST(n AS STRING) IN ('-1', '2')",
            "not chosen",
        ));
        let pipeline = Pipeline::with_nodes(vec![node]);

        for mode in [
            SyntheticGenerationMode::Valid,
            SyntheticGenerationMode::Edge,
        ] {
            let fixture = generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 42, 4, mode)
                .unwrap_or_else(|error| panic!("{mode:?} should keep -1 numeric: {error}"));
            let text = std::str::from_utf8(fixture.csv.content.as_slice()).expect("CSV UTF-8");
            assert!(!text.contains("'-1"), "the negative must not be formula-escaped: {text}");
            let records = csv::Reader::from_reader(fixture.csv.content.as_slice())
                .records()
                .collect::<Result<Vec<_>, _>>()
                .expect("CSV records");
            assert!(records
                .iter()
                .all(|record| record.get(0) == Some("-1") || record.get(0) == Some("2")));
        }
    }

    #[test]
    fn pipeline_csv_rule_check_intersects_numeric_bounds_and_in_sets() {
        let mut node = Node::new(
            ("node_1").try_into().expect("valid fixture ID"),
            "Numeric intersections",
        );
        node.add_validation(Validation::new("range", "n BETWEEN 1 AND 5", "outside"));
        node.add_validation(Validation::new(
            "choice",
            "CAST(n AS STRING) IN ('3', '4')",
            "not chosen",
        ));
        let pipeline = Pipeline::with_nodes(vec![node]);

        for mode in [
            SyntheticGenerationMode::Valid,
            SyntheticGenerationMode::Edge,
        ] {
            let fixture = generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 42, 5, mode)
                .unwrap_or_else(|error| panic!("{mode:?} generation should intersect: {error}"));
            let records = csv::Reader::from_reader(fixture.csv.content.as_slice())
                .records()
                .collect::<Result<Vec<_>, _>>()
                .expect("CSV records");
            assert_eq!(records.len(), 5);
            for record in records {
                let value = record.get(0).expect("n value");
                assert!(value == "3" || value == "4", "{mode:?}: {value}");
            }
        }

        // A fractional allowed value intersects integer-spelled bounds: `V.in_range` renders
        // `1.0 .. 2.0` as `BETWEEN 1 AND 2`.
        let mut node = Node::new(
            ("node_2").try_into().expect("valid fixture ID"),
            "Fractional intersection",
        );
        node.add_validation(Validation::new("range", "f BETWEEN 1 AND 2", "outside"));
        node.add_validation(Validation::new(
            "choice",
            "CAST(f AS STRING) IN ('1.5', '2.5')",
            "not chosen",
        ));
        let fractional = Pipeline::with_nodes(vec![node]);
        let fixture = generate_synthetic_dataset_from_pipeline_adapter(
            &fractional,
            42,
            4,
            SyntheticGenerationMode::Valid,
        )
        .expect("fractional intersection should generate");
        let records = csv::Reader::from_reader(fixture.csv.content.as_slice())
            .records()
            .collect::<Result<Vec<_>, _>>()
            .expect("CSV records");
        assert!(records.iter().all(|record| record.get(0) == Some("1.5")));

        let invalid = generate_synthetic_dataset_from_pipeline_adapter(
            &pipeline,
            42,
            5,
            SyntheticGenerationMode::Invalid,
        )
        .expect("invalid mode should violate the set without failing evaluation");
        let records = csv::Reader::from_reader(invalid.csv.content.as_slice())
            .records()
            .collect::<Result<Vec<_>, _>>()
            .expect("CSV records");
        assert_eq!(records.len(), 5);
        for record in records {
            assert_ne!(record.get(0), Some("3"));
            assert_ne!(record.get(0), Some("4"));
        }
    }

    #[test]
    fn pipeline_csv_rule_check_rejects_formula_renamed_headers() {
        for expression in ["\"=status\" = 'paid'", "\"-amount\" > 10"] {
            let mut node = Node::new(
                ("node_1").try_into().expect("valid fixture ID"),
                "CSV header policy",
            );
            node.add_validation(Validation::new("protected header", expression, "outside"));
            let pipeline = Pipeline::with_nodes(vec![node]);
            for mode in [
                SyntheticGenerationMode::Valid,
                SyntheticGenerationMode::Edge,
                SyntheticGenerationMode::Invalid,
            ] {
                let failure =
                    generate_synthetic_dataset_from_pipeline_adapter(&pipeline, 42, 2, mode)
                        .expect_err("CSV headers no longer match the enforced column references");
                let SyntheticDataError::RuleCheck {
                    mode: reported_mode,
                    expectation,
                    reason,
                    ..
                } = failure
                else {
                    panic!("expected a rule-check failure, got: {failure:?}");
                };
                assert_eq!(reported_mode, mode);
                assert_eq!(expectation, "evaluate");
                assert!(
                    reason.contains("CSV formula protection renamed header"),
                    "{reason}"
                );
                assert!(!reason.contains("Resolved plan until failure"), "{reason}");
            }
        }
    }
}
