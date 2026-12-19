//! Pure business logic for column profiling / statistics.
//!
//! Functional core: validates backend-neutral column profile facts and formats
//! display profiles. Backend adapters own DataFrame, dtype, and value conversion.

use std::fmt;
use thiserror::Error;

const MIN_COLUMN_WIDTH: usize = 6;
const MIN_TYPE_WIDTH: usize = 4;
const TABLE_OUTPUT_CAPACITY_BYTES: usize = 256;
const COMPACT_PROFILE_LINE_CAPACITY: usize = 5;
const PERCENT_SCALE: f64 = 100.0;
/// Magnitudes below this print in scientific notation, where two decimals would
/// show a nonzero value as zero.
const SCIENTIFIC_BELOW: f64 = 0.01;
/// Magnitude at which a plain two-decimal rendering stops being readable: `1e308` printed a
/// 309-character integer part in the profile table.
const SCIENTIFIC_ABOVE: f64 = 1.0e15;
const STATISTIC_DECIMALS: usize = 2;
const COUNT_ROW: &str = "row_count";
const COUNT_NULL: &str = "null_count";
const COUNT_UNIQUE: &str = "unique_count";
const COUNT_TOP_FREQ: &str = "top_freq";

/// Backend-neutral facts needed to render one column profile.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnProfileFacts {
    pub column_name: String,
    pub dtype: String,
    pub row_count: u64,
    pub null_count: u64,
    /// Distinct non-null values; missing values are reported by `null_count`.
    pub unique_count: u64,
    pub min: Option<String>,
    pub max: Option<String>,
    pub mean: Option<f64>,
    pub top_value: Option<String>,
    pub top_freq: u64,
}

/// Per-column statistics ready for display.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnProfile {
    pub column_name: String,
    pub dtype: String,
    pub row_count: u32,
    pub null_count: u32,
    pub null_pct: f64,
    /// Distinct non-null values; missing values are reported by `null_count`.
    pub unique_count: u32,
    pub min: Option<String>,
    pub max: Option<String>,
    pub mean: Option<f64>,
    pub top_value: Option<String>,
    pub top_freq: u32,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum ColumnProfileError {
    #[error("column profile is missing a column name")]
    EmptyColumnName,
    #[error("column profile for {column_name} is missing a dtype")]
    EmptyDtype { column_name: String },
    #[error("null count {null_count} exceeds row count {row_count} for column {column_name}")]
    NullCountExceedsRows {
        column_name: String,
        null_count: u64,
        row_count: u64,
    },
    #[error("unique count {unique_count} exceeds row count {row_count} for column {column_name}")]
    UniqueCountExceedsRows {
        column_name: String,
        unique_count: u64,
        row_count: u64,
    },
    #[error("top frequency {top_freq} exceeds row count {row_count} for column {column_name}")]
    TopFrequencyExceedsRows {
        column_name: String,
        top_freq: u64,
        row_count: u64,
    },
    #[error("column {column_name} has top frequency {top_freq} without a top value")]
    TopFrequencyWithoutValue { column_name: String, top_freq: u64 },
    #[error("column {column_name} has top value {top_value:?} with zero frequency")]
    TopValueWithZeroFrequency {
        column_name: String,
        top_value: String,
    },
    #[error("{count_name} {value} exceeds supported display range for column {column_name}")]
    CountOutOfRange {
        column_name: String,
        count_name: &'static str,
        value: u64,
    },
}

impl fmt::Display for ColumnProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} rows, {} nulls ({:.1}%), {} unique",
            self.column_name, self.row_count, self.null_count, self.null_pct, self.unique_count
        )
    }
}

/// Compute display profiles from backend-neutral facts.
///
/// Pure function — no side effects. Returns one `ColumnProfile` per input fact,
/// in the same order as the provided facts.
pub fn compute_column_profiles(
    facts: &[ColumnProfileFacts],
) -> Result<Vec<ColumnProfile>, ColumnProfileError> {
    let mut profiles = Vec::with_capacity(facts.len());
    for fact in facts {
        profiles.push(profile_from_facts(fact)?);
    }
    Ok(profiles)
}

fn profile_from_facts(fact: &ColumnProfileFacts) -> Result<ColumnProfile, ColumnProfileError> {
    validate_profile_facts(fact)?;

    let row_count = checked_display_count(fact, COUNT_ROW, fact.row_count)?;
    let null_count = checked_display_count(fact, COUNT_NULL, fact.null_count)?;
    let unique_count = checked_display_count(fact, COUNT_UNIQUE, fact.unique_count)?;
    let top_freq = checked_display_count(fact, COUNT_TOP_FREQ, fact.top_freq)?;

    Ok(ColumnProfile {
        column_name: fact.column_name.clone(),
        dtype: fact.dtype.clone(),
        row_count,
        null_count,
        null_pct: null_percentage(fact.row_count, fact.null_count),
        unique_count,
        min: fact.min.clone(),
        max: fact.max.clone(),
        mean: fact.mean,
        top_value: fact.top_value.clone(),
        top_freq,
    })
}

fn validate_profile_facts(fact: &ColumnProfileFacts) -> Result<(), ColumnProfileError> {
    let column_name = fact.column_name.trim();
    if column_name.is_empty() {
        return Err(ColumnProfileError::EmptyColumnName);
    }
    if fact.dtype.trim().is_empty() {
        return Err(ColumnProfileError::EmptyDtype {
            column_name: fact.column_name.clone(),
        });
    }
    if fact.null_count > fact.row_count {
        return Err(ColumnProfileError::NullCountExceedsRows {
            column_name: fact.column_name.clone(),
            null_count: fact.null_count,
            row_count: fact.row_count,
        });
    }
    if fact.unique_count > fact.row_count {
        return Err(ColumnProfileError::UniqueCountExceedsRows {
            column_name: fact.column_name.clone(),
            unique_count: fact.unique_count,
            row_count: fact.row_count,
        });
    }
    if fact.top_freq > fact.row_count {
        return Err(ColumnProfileError::TopFrequencyExceedsRows {
            column_name: fact.column_name.clone(),
            top_freq: fact.top_freq,
            row_count: fact.row_count,
        });
    }
    validate_top_value(fact)?;
    // A non-finite mean is a fact about the data (`NaN`/`inf` in a float column), not a
    // malformed profile: `format_statistic` renders it, so a display option must not fail
    // the run over it.
    Ok(())
}

fn validate_top_value(fact: &ColumnProfileFacts) -> Result<(), ColumnProfileError> {
    match (&fact.top_value, fact.top_freq) {
        (None, 0) => Ok(()),
        (None, top_freq) => Err(ColumnProfileError::TopFrequencyWithoutValue {
            column_name: fact.column_name.clone(),
            top_freq,
        }),
        (Some(top_value), 0) => Err(ColumnProfileError::TopValueWithZeroFrequency {
            column_name: fact.column_name.clone(),
            top_value: top_value.clone(),
        }),
        (Some(_), _) => Ok(()),
    }
}

fn checked_display_count(
    fact: &ColumnProfileFacts,
    count_name: &'static str,
    value: u64,
) -> Result<u32, ColumnProfileError> {
    u32::try_from(value).map_err(|_| ColumnProfileError::CountOutOfRange {
        column_name: fact.column_name.clone(),
        count_name,
        value,
    })
}

fn null_percentage(row_count: u64, null_count: u64) -> f64 {
    if row_count == 0 {
        return 0.0;
    }
    (null_count as f64 / row_count as f64) * PERCENT_SCALE
}

/// Format a profile statistic with two decimals, or in scientific notation
/// (`1.00e-7`, `1.00e308`) where two decimals would show a nonzero value as `0.00`
/// or an integer part too long to read.
pub fn format_statistic(value: f64) -> String {
    let magnitude = value.abs();
    if value != 0.0 && !(SCIENTIFIC_BELOW..SCIENTIFIC_ABOVE).contains(&magnitude) {
        format!("{value:.precision$e}", precision = STATISTIC_DECIMALS)
    } else {
        format!("{value:.precision$}", precision = STATISTIC_DECIMALS)
    }
}

/// Format a ColumnProfile as a compact multi-line string for the stats row.
pub fn format_profile_compact(profile: &ColumnProfile) -> String {
    let mut lines = Vec::with_capacity(COMPACT_PROFILE_LINE_CAPACITY);

    lines.push(format!(
        "null: {} ({:.1}%)",
        profile.null_count, profile.null_pct
    ));
    lines.push(format!("unique: {}", profile.unique_count));

    if let (Some(min), Some(max)) = (&profile.min, &profile.max) {
        lines.push(format!("{min} .. {max}"));
    }

    if let Some(mean) = profile.mean {
        lines.push(format!("mean: {}", format_statistic(mean)));
    }

    if let Some(ref top) = profile.top_value {
        lines.push(format!("top: \"{top}\" (x{})", profile.top_freq));
    }

    lines.join("\n")
}

/// Format profiles as a CLI-friendly table string.
/// Terminal display width of `text` (CJK and emoji occupy two cells).
fn display_width(text: &str) -> usize {
    unicode_width::UnicodeWidthStr::width(text)
}

/// Left-align `text` in `width` display cells.
fn pad_end(text: &str, width: usize) -> String {
    let mut padded = String::with_capacity(text.len().saturating_add(width));
    padded.push_str(text);
    for _ in display_width(text)..width {
        padded.push(' ');
    }
    padded
}

/// Right-align `text` in `width` display cells.
fn pad_start(text: &str, width: usize) -> String {
    let mut padded = String::with_capacity(text.len().saturating_add(width));
    for _ in display_width(text)..width {
        padded.push(' ');
    }
    padded.push_str(text);
    padded
}

pub fn format_profiles_table(profiles: &[ColumnProfile]) -> String {
    debug_assert!(profiles.iter().all(|p| p.null_count <= p.row_count));
    debug_assert!(profiles.iter().all(|p| p.null_pct >= 0.0));

    if profiles.is_empty() {
        return String::from("(no columns)");
    }

    let name_w = profiles
        .iter()
        .map(|p| display_width(&p.column_name))
        .max()
        .unwrap_or(MIN_COLUMN_WIDTH)
        .max(MIN_COLUMN_WIDTH);
    let type_w = profiles
        .iter()
        .map(|p| display_width(&p.dtype))
        .max()
        .unwrap_or(MIN_TYPE_WIDTH)
        .max(MIN_TYPE_WIDTH);

    let mut out = String::with_capacity(TABLE_OUTPUT_CAPACITY_BYTES);

    out.push_str(&format!(
        "{}  {}  {}  {}  {}  {}  {}  {}  {}\n",
        pad_end("Column", name_w),
        pad_end("Type", type_w),
        pad_start("Rows", 5),
        pad_start("Nulls", 10),
        pad_start("Uniq", 6),
        pad_start("Min", 8),
        pad_start("Max", 8),
        pad_start("Mean", 8),
        "Top Value"
    ));
    out.push_str(&format!(
        "{:-<name_w$}  {:-<type_w$}  {:->5}  {:->10}  {:->6}  {:->8}  {:->8}  {:->8}  {:-<14}\n",
        "", "", "", "", "", "", "", "", ""
    ));

    for p in profiles {
        let nulls = format!("{} ({:.0}%)", p.null_count, p.null_pct);
        let min = p.min.as_deref().unwrap_or("-");
        let max = p.max.as_deref().unwrap_or("-");
        let mean = p
            .mean
            .map(format_statistic)
            .unwrap_or_else(|| "-".to_string());
        let top = match &p.top_value {
            Some(v) => format!("\"{}\" (x{})", v, p.top_freq),
            None => "-".to_string(),
        };

        out.push_str(&format!(
            "{}  {}  {}  {}  {}  {}  {}  {}  {}\n",
            pad_end(&p.column_name, name_w),
            pad_end(&p.dtype, type_w),
            pad_start(&p.row_count.to_string(), 5),
            pad_start(&nulls, 10),
            pad_start(&p.unique_count.to_string(), 6),
            pad_start(min, 8),
            pad_start(max, 8),
            pad_start(&mean, 8),
            top
        ));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NUMERIC_COLUMN: &str = "age";
    const STRING_COLUMN: &str = "city";
    const BOOLEAN_COLUMN: &str = "active";
    const INTEGER_DTYPE: &str = "Int64";
    const STRING_DTYPE: &str = "String";
    const BOOLEAN_DTYPE: &str = "Boolean";
    const NUMERIC_ROW_COUNT: u64 = 5;
    const NUMERIC_NULL_COUNT: u64 = 1;
    const NUMERIC_UNIQUE_COUNT: u64 = 3;
    const NUMERIC_MIN: &str = "25";
    const NUMERIC_MAX: &str = "40";
    const NUMERIC_MEAN: f64 = 30.0;
    const NUMERIC_TOP_VALUE: &str = "25";
    const NUMERIC_TOP_FREQ: u64 = 2;
    const STRING_ROW_COUNT: u64 = 4;
    const STRING_NULL_COUNT: u64 = 1;
    const STRING_UNIQUE_COUNT: u64 = 2;
    const STRING_TOP_FREQ: u64 = 2;
    const BOOLEAN_ROW_COUNT: u64 = 4;
    const BOOLEAN_NULL_COUNT: u64 = 1;
    const BOOLEAN_UNIQUE_COUNT: u64 = 2;
    const BOOLEAN_TOP_FREQ: u64 = 2;
    const EXPECTED_SINGLE_PROFILE_COUNT: usize = 1;
    const EXPECTED_PAIR_PROFILE_COUNT: usize = 2;
    const EXPECTED_NULL_PCT: f64 = 20.0;
    const FLOAT_TOLERANCE: f64 = 0.01;
    const FORMAT_ROW_COUNT: u32 = 100;
    const FORMAT_NULL_COUNT: u32 = 5;
    const FORMAT_NULL_PCT: f64 = 5.0;
    const FORMAT_UNIQUE_COUNT: u32 = 42;
    const FORMAT_MEAN: f64 = 42.3;
    const FORMAT_TOP_FREQ: u32 = 8;

    fn numeric_fact() -> ColumnProfileFacts {
        ColumnProfileFacts {
            column_name: NUMERIC_COLUMN.to_string(),
            dtype: INTEGER_DTYPE.to_string(),
            row_count: NUMERIC_ROW_COUNT,
            null_count: NUMERIC_NULL_COUNT,
            unique_count: NUMERIC_UNIQUE_COUNT,
            min: Some(NUMERIC_MIN.to_string()),
            max: Some(NUMERIC_MAX.to_string()),
            mean: Some(NUMERIC_MEAN),
            top_value: Some(NUMERIC_TOP_VALUE.to_string()),
            top_freq: NUMERIC_TOP_FREQ,
        }
    }

    fn string_fact() -> ColumnProfileFacts {
        ColumnProfileFacts {
            column_name: STRING_COLUMN.to_string(),
            dtype: STRING_DTYPE.to_string(),
            row_count: STRING_ROW_COUNT,
            null_count: STRING_NULL_COUNT,
            unique_count: STRING_UNIQUE_COUNT,
            min: Some("LA".to_string()),
            max: Some("NYC".to_string()),
            mean: None,
            top_value: Some("NYC".to_string()),
            top_freq: STRING_TOP_FREQ,
        }
    }

    fn empty_fact(column_name: &str, dtype: &str) -> ColumnProfileFacts {
        ColumnProfileFacts {
            column_name: column_name.to_string(),
            dtype: dtype.to_string(),
            row_count: 0,
            null_count: 0,
            unique_count: 0,
            min: None,
            max: None,
            mean: None,
            top_value: None,
            top_freq: 0,
        }
    }

    #[test]
    fn compute_column_profiles_accepts_numeric_facts() {
        let profiles = compute_column_profiles(&[numeric_fact()]).expect("valid facts should pass");

        assert_eq!(profiles.len(), EXPECTED_SINGLE_PROFILE_COUNT);
        let profile = &profiles[0];
        assert_eq!(profile.column_name, NUMERIC_COLUMN);
        assert_eq!(
            profile.row_count,
            u32::try_from(NUMERIC_ROW_COUNT).expect("numeric row count should fit")
        );
        assert_eq!(
            profile.null_count,
            u32::try_from(NUMERIC_NULL_COUNT).expect("numeric null count should fit")
        );
        assert!((profile.null_pct - EXPECTED_NULL_PCT).abs() < FLOAT_TOLERANCE);
        assert_eq!(
            profile.unique_count,
            u32::try_from(NUMERIC_UNIQUE_COUNT).expect("numeric unique count should fit")
        );
        assert_eq!(profile.min.as_deref(), Some(NUMERIC_MIN));
        assert_eq!(profile.max.as_deref(), Some(NUMERIC_MAX));
        assert!(profile.mean.is_some());
        assert!((profile.mean.unwrap_or_default() - NUMERIC_MEAN).abs() < FLOAT_TOLERANCE);
        assert_eq!(profile.top_value.as_deref(), Some(NUMERIC_TOP_VALUE));
        assert_eq!(
            profile.top_freq,
            u32::try_from(NUMERIC_TOP_FREQ).expect("numeric top frequency should fit")
        );
    }

    #[test]
    fn compute_column_profiles_accepts_string_and_boolean_facts() {
        let boolean_fact = ColumnProfileFacts {
            column_name: BOOLEAN_COLUMN.to_string(),
            dtype: BOOLEAN_DTYPE.to_string(),
            row_count: BOOLEAN_ROW_COUNT,
            null_count: BOOLEAN_NULL_COUNT,
            unique_count: BOOLEAN_UNIQUE_COUNT,
            min: None,
            max: None,
            mean: None,
            top_value: Some("true".to_string()),
            top_freq: BOOLEAN_TOP_FREQ,
        };
        let profiles = compute_column_profiles(&[string_fact(), boolean_fact])
            .expect("valid string and boolean facts should pass");

        assert_eq!(profiles.len(), EXPECTED_PAIR_PROFILE_COUNT);
        assert_eq!(profiles[0].column_name, STRING_COLUMN);
        assert_eq!(profiles[0].min.as_deref(), Some("LA"));
        assert_eq!(profiles[0].max.as_deref(), Some("NYC"));
        assert!(profiles[0].mean.is_none());
        assert_eq!(profiles[1].column_name, BOOLEAN_COLUMN);
        assert!(profiles[1].mean.is_none());
    }

    #[test]
    fn compute_column_profiles_accepts_empty_table_facts() {
        let profiles = compute_column_profiles(&[
            empty_fact("a", INTEGER_DTYPE),
            empty_fact("b", STRING_DTYPE),
        ])
        .expect("empty column facts should produce documented empty stats");

        assert_eq!(profiles.len(), EXPECTED_PAIR_PROFILE_COUNT);
        for profile in &profiles {
            assert_eq!(profile.row_count, 0);
            assert_eq!(profile.null_count, 0);
            assert_eq!(profile.unique_count, 0);
            assert!(profile.min.is_none());
            assert!(profile.max.is_none());
            assert!(profile.mean.is_none());
            assert!(profile.top_value.is_none());
        }
    }

    #[test]
    fn compute_column_profiles_rejects_missing_column_name() {
        let mut fact = numeric_fact();
        fact.column_name.clear();

        let error = compute_column_profiles(&[fact]).expect_err("missing name should fail closed");

        assert!(matches!(error, ColumnProfileError::EmptyColumnName));
    }

    #[test]
    fn compute_column_profiles_rejects_missing_dtype() {
        let mut fact = numeric_fact();
        fact.dtype.clear();

        let error = compute_column_profiles(&[fact]).expect_err("missing dtype should fail closed");

        assert!(matches!(error, ColumnProfileError::EmptyDtype { .. }));
    }

    #[test]
    fn compute_column_profiles_rejects_inconsistent_counts() {
        let mut fact = numeric_fact();
        fact.null_count = fact.row_count.saturating_add(1);

        let error = compute_column_profiles(&[fact]).expect_err("bad counts should fail closed");

        assert!(matches!(
            error,
            ColumnProfileError::NullCountExceedsRows { .. }
        ));
    }

    #[test]
    fn compute_column_profiles_renders_a_non_finite_mean() {
        // A float column holding NaN or infinities has a non-finite mean; that is data, not
        // a malformed profile, and `--profile` must not fail the run over it.
        for (mean, expected) in [
            (f64::NAN, "NaN"),
            (f64::INFINITY, "inf"),
            (f64::NEG_INFINITY, "-inf"),
        ] {
            let mut fact = numeric_fact();
            fact.mean = Some(mean);
            let profile = compute_column_profiles(&[fact]).expect("a non-finite mean is a fact");
            assert_eq!(format_statistic(profile[0].mean.expect("mean")), expected);
        }
    }

    #[test]
    fn compute_column_profiles_rejects_top_value_mismatch() {
        let mut fact = numeric_fact();
        fact.top_value = None;

        let error =
            compute_column_profiles(&[fact]).expect_err("top freq without value should fail");

        assert!(matches!(
            error,
            ColumnProfileError::TopFrequencyWithoutValue { .. }
        ));
    }

    #[test]
    fn wide_values_pad_by_display_width_not_char_count() {
        assert_eq!(display_width("東京"), 4);
        assert_eq!(display_width("ada"), 3);

        assert_eq!(display_width(&pad_end("東京", 6)), 6);
        assert_eq!(pad_end("東京", 6), "東京  ");
        assert_eq!(display_width(&pad_start("東京", 6)), 6);
        assert_eq!(pad_start("10", 4), "  10");
    }

    #[test]
    fn format_profiles_table_formats_backend_neutral_profiles() {
        let profiles = compute_column_profiles(&[string_fact(), numeric_fact()])
            .expect("valid facts should format");

        let table = format_profiles_table(&profiles);

        assert!(table.contains(STRING_COLUMN));
        assert!(table.contains(NUMERIC_COLUMN));
        assert!(table.contains("NYC"));
    }

    #[test]
    fn format_profiles_table_documents_empty_columns() {
        let table = format_profiles_table(&[]);

        assert_eq!(table, "(no columns)");
    }

    #[test]
    fn format_profile_compact_formats_profile_lines() {
        let profile = ColumnProfile {
            column_name: NUMERIC_COLUMN.to_string(),
            dtype: INTEGER_DTYPE.to_string(),
            row_count: FORMAT_ROW_COUNT,
            null_count: FORMAT_NULL_COUNT,
            null_pct: FORMAT_NULL_PCT,
            unique_count: FORMAT_UNIQUE_COUNT,
            min: Some("18".to_string()),
            max: Some("85".to_string()),
            mean: Some(FORMAT_MEAN),
            top_value: Some(NUMERIC_TOP_VALUE.to_string()),
            top_freq: FORMAT_TOP_FREQ,
        };

        let compact = format_profile_compact(&profile);

        assert!(compact.contains("null: 5 (5.0%)"));
        assert!(compact.contains("unique: 42"));
        assert!(compact.contains("18 .. 85"));
        assert!(compact.contains("mean: 42.30"));
        assert!(compact.contains("top: \"25\" (x8)"));
    }

    #[test]
    fn format_statistic_keeps_small_nonzero_values_visible() {
        for (value, expected) in [
            (0.0, "0.00"),
            (30.0, "30.00"),
            (42.3, "42.30"),
            (-7.256, "-7.26"),
            (0.01, "0.01"),
            (0.0099, "9.90e-3"),
            (1.0e-7, "1.00e-7"),
            (-0.000_123_456, "-1.23e-4"),
            // A huge magnitude keeps two significant decimals instead of a 309-digit integer
            // part (`1e308` used to print in full).
            (1.0e15, "1.00e15"),
            (1.0e308, "1.00e308"),
            (-1.7e18, "-1.70e18"),
        ] {
            assert_eq!(format_statistic(value), expected, "{value}");
        }
    }

    #[test]
    fn format_profiles_table_shows_a_tiny_mean_in_scientific_notation() {
        let mut fact = numeric_fact();
        fact.mean = Some(2.5e-7);
        let profiles = compute_column_profiles(&[fact]).expect("valid facts should format");

        let table = format_profiles_table(&profiles);
        let compact = format_profile_compact(&profiles[0]);

        assert!(table.contains("2.50e-7"), "{table}");
        assert!(compact.contains("mean: 2.50e-7"), "{compact}");
    }
}
