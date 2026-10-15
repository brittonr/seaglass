//! Functional core: CSV column type detection and inference
use polars::prelude::*;

const EMPTY_CONFIDENCE: f32 = 0.0;
const MAX_CONFIDENCE: f32 = 1.0;
const MIXED_TYPE_CONFIDENCE_THRESHOLD: f32 = 0.6;
pub(super) const DEFAULT_TYPE_SAMPLE_ROWS: usize = 100;
const MAX_COLUMN_TYPE_SCAN_ROWS: usize = 1_000;
const PREVIEW_SAMPLE_VALUES: usize = 5;
pub(super) const TYPE_SAMPLE_STRING_LIMIT: usize = 50;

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
    /// Column name
    pub name: String,
    /// Detected type
    pub detected_type: DetectedColumnType,
    /// Confidence score (0.0 to 1.0)
    pub confidence: f32,
    /// Sample values that led to this detection
    pub sample_values: Vec<String>,
    /// Number of values analyzed
    pub values_analyzed: usize,
    /// Number of null/empty values found
    pub null_count: usize,
}

/// Analyze column type based on sample values
pub fn analyze_column_type(values: &[String]) -> (DetectedColumnType, f32) {
    if values.is_empty() {
        return (DetectedColumnType::Text, EMPTY_CONFIDENCE);
    }

    debug_assert!(!values.is_empty(), "column analysis needs samples");
    debug_assert!(
        values.iter().all(|value| !value.contains('\0')),
        "CSV sample values should not contain NUL bytes"
    );

    let mut type_counts = std::collections::HashMap::new();
    let mut total_valid = 0usize;

    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }

        let detected_type = classify_value(trimmed);
        let entry = type_counts.entry(detected_type).or_insert(0usize);
        *entry = entry.saturating_add(1);
        total_valid = total_valid.saturating_add(1);
    }

    if total_valid == 0 {
        return (DetectedColumnType::Text, EMPTY_CONFIDENCE);
    }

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

/// Classify a single value into a type
pub fn classify_value(value: &str) -> DetectedColumnType {
    debug_assert!(
        !value.contains('\0'),
        "CSV values should not contain NUL bytes"
    );
    debug_assert!(
        value.is_char_boundary(value.len()),
        "value should end on char boundary"
    );

    let lower_value = value.to_lowercase();
    if matches!(
        lower_value.as_str(),
        "true" | "false" | "yes" | "no" | "1" | "0"
    ) {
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

/// Check if a value matches common date patterns
pub fn is_date_pattern(value: &str) -> bool {
    // Common date patterns
    let date_patterns = [
        r"^\d{4}-\d{2}-\d{2}$",       // YYYY-MM-DD
        r"^\d{2}/\d{2}/\d{4}$",       // MM/DD/YYYY
        r"^\d{2}-\d{2}-\d{4}$",       // MM-DD-YYYY
        r"^\d{4}/\d{2}/\d{2}$",       // YYYY/MM/DD
        r"^\d{1,2}/\d{1,2}/\d{2,4}$", // M/D/YY or MM/DD/YYYY
        r"^\d{1,2}-\d{1,2}-\d{2,4}$", // M-D-YY or MM-DD-YYYY
    ];

    date_patterns.iter().any(|pattern| {
        if let Ok(re) = regex::Regex::new(pattern) {
            re.is_match(value)
        } else {
            false
        }
    })
}

/// Check if a value matches common datetime patterns  
pub fn is_datetime_pattern(value: &str) -> bool {
    // Check for ISO format or common datetime patterns
    let datetime_patterns = [
        r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}", // ISO format
        r"^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}", // SQL format
        r"^\d{2}/\d{2}/\d{4} \d{2}:\d{2}:\d{2}", // US format with time
        r"^\d{2}-\d{2}-\d{4} \d{2}:\d{2}:\d{2}", // EU format with time
    ];

    datetime_patterns.iter().any(|pattern| {
        if let Ok(re) = regex::Regex::new(pattern) {
            re.is_match(value)
        } else {
            false
        }
    })
}

/// Detect column types from CSV lines
pub fn detect_column_types(
    lines: &[&str],
    separator_byte: u8,
    has_header: bool,
) -> (Vec<ColumnTypeInfo>, f32) {
    if lines.is_empty() {
        return (Vec::new(), 0.0);
    }

    debug_assert!(!lines.is_empty(), "column type detection needs rows");
    debug_assert!(separator_byte.is_ascii(), "CSV delimiter should be ASCII");

    let start_row = if has_header { 1 } else { 0 };
    let separator_char = separator_byte as char;

    let first_row = lines[0].split(separator_char).collect::<Vec<_>>();
    let column_count = first_row.len();
    debug_assert!(column_count > 0, "CSV rows should have at least one column");

    // Collect column names
    let column_names: Vec<String> = if has_header {
        first_row.iter().map(|s| s.trim().to_string()).collect()
    } else {
        (0..column_count).map(|i| format!("column_{i}")).collect()
    };

    // Collect values for each column
    let mut column_values: Vec<Vec<String>> = vec![Vec::new(); column_count];
    let mut total_confidence = 0.0;

    for line in lines.iter().skip(start_row).take(MAX_COLUMN_TYPE_SCAN_ROWS) {
        let values: Vec<&str> = line.split(separator_char).collect();
        for (i, value) in values.iter().enumerate() {
            if i < column_count {
                column_values[i].push(value.trim().to_string());
            }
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
            null_count: values.iter().filter(|v| v.trim().is_empty()).count(),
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
