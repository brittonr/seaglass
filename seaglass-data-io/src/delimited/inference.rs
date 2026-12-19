//! Functional core: CSV column type detection and inference
use polars::prelude::*;

const EMPTY_CONFIDENCE: f32 = 0.0;
const MAX_CONFIDENCE: f32 = 1.0;
const MIXED_TYPE_CONFIDENCE_THRESHOLD: f32 = 0.6;
/// Records after the header that column type detection scans.
pub(crate) const MAX_COLUMN_TYPE_SCAN_ROWS: usize = 1_000;
const PREVIEW_SAMPLE_VALUES: usize = 5;

/// Detected column type information
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DetectedColumnType {
    Text,
    Integer,
    Float,
    Boolean,
    Date,
    DateTime,
    Mixed, // Contains multiple types
}

impl DetectedColumnType {
    /// Map a materialized Polars dtype onto the detection vocabulary.
    ///
    /// Used when the reader resolves more columns than the sample could analyze,
    /// for example on ragged records that widen past the first record.
    pub fn from_polars_dtype(dtype: &DataType) -> Self {
        match dtype {
            DataType::Boolean => Self::Boolean,
            DataType::Date => Self::Date,
            DataType::Datetime(_, _) => Self::DateTime,
            DataType::Int8
            | DataType::Int16
            | DataType::Int32
            | DataType::Int64
            | DataType::UInt8
            | DataType::UInt16
            | DataType::UInt32
            | DataType::UInt64 => Self::Integer,
            DataType::Float32 | DataType::Float64 => Self::Float,
            DataType::String => Self::Text,
            _ => Self::Mixed,
        }
    }

    /// Convert to Polars DataType for schema specification
    pub fn to_polars_type(&self) -> Option<DataType> {
        match self {
            DetectedColumnType::Text => Some(DataType::String),
            DetectedColumnType::Integer => Some(DataType::Int64),
            DetectedColumnType::Float => Some(DataType::Float64),
            DetectedColumnType::Boolean => Some(DataType::Boolean),
            DetectedColumnType::Date => Some(DataType::Date),
            DetectedColumnType::DateTime => Some(DataType::Datetime(TimeUnit::Microseconds, None)),
            DetectedColumnType::Mixed => Some(DataType::String), // Default to string for mixed types
        }
    }

    /// Get human-readable name for UI display
    pub fn display_name(&self) -> &'static str {
        match self {
            DetectedColumnType::Text => "Text",
            DetectedColumnType::Integer => "Integer",
            DetectedColumnType::Float => "Decimal",
            DetectedColumnType::Boolean => "Boolean",
            DetectedColumnType::Date => "Date",
            DetectedColumnType::DateTime => "DateTime",
            DetectedColumnType::Mixed => "Mixed",
        }
    }
}

/// Column type analysis result
#[derive(Debug, Clone)]
pub struct ColumnTypeInfo {
    /// Column name; standalone detection decodes source headers without trimming.
    /// Paired auto-imports use the DataFrame's resolved column names.
    pub name: String,
    /// Detected type
    pub detected_type: DetectedColumnType,
    /// Confidence score (0.0 to 1.0)
    pub confidence: f32,
    /// Decoded sample field contents, including leading and trailing whitespace.
    /// Missing trailing fields are represented by empty strings at their row positions.
    pub sample_values: Vec<String>,
    /// Number of sampled records, including empty or missing fields.
    pub values_analyzed: usize,
    /// Number of empty or missing fields (the default reader's null values).
    /// Nonempty whitespace-only fields remain non-null.
    pub null_count: usize,
}

/// Analyze column type from owned or borrowed sample values without collecting them.
/// Embedded NUL characters are accepted as field data.
/// Compatible integer/float samples share one candidate and confidence.
/// Floats widen integers; `0`/`1` join other numbers only without explicit
/// boolean words. Bit-only samples retain their boolean interpretation.
pub fn analyze_column_type(
    values: impl IntoIterator<Item = impl AsRef<str>>,
) -> (DetectedColumnType, f32) {
    let mut type_counts = std::collections::HashMap::new();
    let mut total_valid = 0usize;
    let mut numeric_boolean_count = 0usize;

    for value in values {
        let value = value.as_ref();
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }

        let detected_type = classify_value(trimmed);
        if matches!(trimmed, "0" | "1") {
            numeric_boolean_count = numeric_boolean_count.saturating_add(1);
        }
        let entry = type_counts.entry(detected_type).or_insert(0usize);
        *entry = entry.saturating_add(1);
        total_valid = total_valid.saturating_add(1);
    }

    if total_valid == 0 {
        return (DetectedColumnType::Text, EMPTY_CONFIDENCE);
    }

    promote_numeric_types(&mut type_counts, numeric_boolean_count);

    let (most_common_type, count) = type_counts
        .iter()
        .max_by_key(|(_, &count)| count)
        .map(|(t, &c)| (t.clone(), c))
        .unwrap_or((DetectedColumnType::Text, 0));

    let confidence = count as f32 / total_valid as f32;
    debug_assert!(confidence.is_finite(), "type confidence must be finite");
    debug_assert!(
        (EMPTY_CONFIDENCE..=MAX_CONFIDENCE).contains(&confidence),
        "type confidence must be normalized"
    );

    if confidence < MIXED_TYPE_CONFIDENCE_THRESHOLD && type_counts.len() > 1 {
        (DetectedColumnType::Mixed, confidence)
    } else {
        (most_common_type, confidence)
    }
}

fn promote_numeric_types(
    type_counts: &mut std::collections::HashMap<DetectedColumnType, usize>,
    numeric_boolean_count: usize,
) {
    if numeric_boolean_count > 0
        && type_counts.get(&DetectedColumnType::Boolean) == Some(&numeric_boolean_count)
    {
        let numeric_type = if type_counts.contains_key(&DetectedColumnType::Float) {
            DetectedColumnType::Float
        } else if type_counts.contains_key(&DetectedColumnType::Integer) {
            DetectedColumnType::Integer
        } else {
            return;
        };
        type_counts.remove(&DetectedColumnType::Boolean);
        let count = type_counts.entry(numeric_type).or_insert(0usize);
        *count = count.saturating_add(numeric_boolean_count);
    }

    let Some(float_count) = type_counts.get(&DetectedColumnType::Float).copied() else {
        return;
    };
    if let Some(integer_count) = type_counts.remove(&DetectedColumnType::Integer) {
        type_counts.insert(
            DetectedColumnType::Float,
            float_count.saturating_add(integer_count),
        );
    }
}

/// Classify a single value into a type, accepting embedded NUL characters as field data.
pub fn classify_value(value: &str) -> DetectedColumnType {
    if parse_boolean(value).is_some() {
        return DetectedColumnType::Boolean;
    }

    // Integer check
    if value.parse::<i64>().is_ok() {
        return DetectedColumnType::Integer;
    }

    // Float check
    if value.parse::<f64>().is_ok() {
        return DetectedColumnType::Float;
    }

    // Date/DateTime checks
    if is_datetime_pattern(value) {
        return DetectedColumnType::DateTime;
    }

    if is_date_pattern(value) {
        return DetectedColumnType::Date;
    }

    // Default to text
    DetectedColumnType::Text
}

pub(super) fn parse_boolean(value: &str) -> Option<bool> {
    if value == "1" || value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("yes") {
        Some(true)
    } else if value == "0"
        || value.eq_ignore_ascii_case("false")
        || value.eq_ignore_ascii_case("no")
    {
        Some(false)
    } else {
        None
    }
}

/// Check whether a value matches common date patterns with ASCII digits.
pub fn is_date_pattern(value: &str) -> bool {
    // Common date patterns
    static DATE_PATTERNS: std::sync::LazyLock<Result<regex::RegexSet, regex::Error>> =
        std::sync::LazyLock::new(|| {
            regex::RegexSetBuilder::new([
                r"^\d{4}-\d{2}-\d{2}$",       // YYYY-MM-DD
                r"^\d{2}/\d{2}/\d{4}$",       // MM/DD/YYYY
                r"^\d{2}-\d{2}-\d{4}$",       // MM-DD-YYYY
                r"^\d{4}/\d{2}/\d{2}$",       // YYYY/MM/DD
                r"^\d{1,2}/\d{1,2}/\d{2,4}$", // M/D/YY or MM/DD/YYYY
                r"^\d{1,2}-\d{1,2}-\d{2,4}$", // M-D-YY or MM-DD-YYYY
            ])
            .unicode(false)
            .build()
        });
    DATE_PATTERNS
        .as_ref()
        .is_ok_and(|patterns| patterns.is_match(value))
}

/// Check whether a complete value matches a common datetime pattern with ASCII digits.
/// Fractional seconds and `Z`/numeric timezone offsets are accepted; trailing text is not.
pub fn is_datetime_pattern(value: &str) -> bool {
    // Check for ISO format or common datetime patterns
    static DATETIME_PATTERNS: std::sync::LazyLock<Result<regex::RegexSet, regex::Error>> =
        std::sync::LazyLock::new(|| {
            regex::RegexSetBuilder::new([
                concat!(
                    r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}",
                    r"(?:[.,]\d+)?(?: ?(?:[Zz]|[+-]\d{2}(?::?\d{2})?))?$"
                ), // ISO format
                concat!(
                    r"^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}",
                    r"(?:[.,]\d+)?(?: ?(?:[Zz]|[+-]\d{2}(?::?\d{2})?))?$"
                ), // SQL format
                concat!(
                    r"^\d{2}/\d{2}/\d{4} \d{2}:\d{2}:\d{2}",
                    r"(?:[.,]\d+)?(?: ?(?:[Zz]|[+-]\d{2}(?::?\d{2})?))?$"
                ), // US format with time
                concat!(
                    r"^\d{2}-\d{2}-\d{4} \d{2}:\d{2}:\d{2}",
                    r"(?:[.,]\d+)?(?: ?(?:[Zz]|[+-]\d{2}(?::?\d{2})?))?$"
                ), // EU format with time
            ])
            .unicode(false)
            .build()
        });
    DATETIME_PATTERNS
        .as_ref()
        .is_ok_and(|patterns| patterns.is_match(value))
}

/// Detect column types from decoded CSV records, one `Vec` of cells per logical
/// record as the detected dialect parsed them (quoted separators and newlines
/// already inside their cells). The first record names the columns when
/// `has_header`; at most 1,000 later records are scanned.
/// Missing trailing fields retain their row positions as empty samples.
pub fn detect_column_types(rows: &[Vec<String>], has_header: bool) -> (Vec<ColumnTypeInfo>, f32) {
    let Some(first_row) = rows.first() else {
        return (Vec::new(), 0.0);
    };

    let start_row = if has_header { 1 } else { 0 };
    let column_count = first_row.len();
    debug_assert!(column_count > 0, "CSV rows should have at least one column");

    // Collect column names
    let column_names: Vec<String> = if has_header {
        first_row.clone()
    } else {
        (0..column_count).map(|i| format!("column_{i}")).collect()
    };

    // Collect values for each column
    let mut column_values: Vec<Vec<String>> = vec![Vec::new(); column_count];
    let mut total_confidence = 0.0;

    for row in rows.iter().skip(start_row).take(MAX_COLUMN_TYPE_SCAN_ROWS) {
        let mut fields = row.iter();
        for values in &mut column_values {
            values.push(fields.next().cloned().unwrap_or_default());
        }
    }

    // Analyze each column
    let mut column_types = Vec::with_capacity(column_values.len());
    for (i, values) in column_values.iter().enumerate() {
        let (detected_type, confidence) = analyze_column_type(values);
        total_confidence += confidence;

        let column_info = ColumnTypeInfo {
            name: column_names
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("column_{i}")),
            detected_type,
            confidence,
            sample_values: values.iter().take(PREVIEW_SAMPLE_VALUES).cloned().collect(),
            values_analyzed: values.len(),
            null_count: values.iter().filter(|value| value.is_empty()).count(),
        };

        column_types.push(column_info);
    }

    let overall_confidence = if column_count > 0 {
        total_confidence / column_count as f32
    } else {
        EMPTY_CONFIDENCE
    };

    debug_assert!(
        column_types.len() == column_count,
        "detected type count should match column count"
    );
    debug_assert!(
        overall_confidence.is_finite(),
        "overall confidence must be finite"
    );

    (column_types, overall_confidence)
}
