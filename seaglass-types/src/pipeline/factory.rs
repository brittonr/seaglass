//! Factory methods for creating common transformations.

use super::transformation::Transformation;
use crate::transformation_contracts::SubstringTransformIntent;
use std::collections::HashMap;

/// Factory methods for creating common transformations
impl Transformation {
    /// Create a Replace transformation
    pub fn replace(column: &str, from: &str, to: &str) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(2);
        params.insert("from".to_string(), from.to_string());
        params.insert("to".to_string(), to.to_string());

        Self::new(
            "Replace",
            column,
            &format!("Replace '{from}' with '{to}' in '{column}'"),
        )
        .with_params(params)
    }

    /// Create a Trim transformation
    pub fn trim(column: &str) -> Self {
        Self::new("Trim", column, &format!("Trim whitespace from '{column}'"))
    }

    /// Create an UpperCase transformation
    pub fn upper_case(column: &str) -> Self {
        Self::new(
            "UpperCase",
            column,
            &format!("Convert '{column}' to uppercase"),
        )
    }

    /// Create a LowerCase transformation
    pub fn lower_case(column: &str) -> Self {
        Self::new(
            "LowerCase",
            column,
            &format!("Convert '{column}' to lowercase"),
        )
    }

    /// Create a Capitalize transformation
    pub fn capitalize(column: &str) -> Self {
        Self::new("Capitalize", column, &format!("Capitalize '{column}'"))
    }

    /// Create a Substring transformation through the compatibility factory path.
    ///
    /// New transformation-domain callers should prefer the checked owner builder
    /// in `seaglass_transformations::factory_owner`; this method preserves the
    /// historical model-facade constructor without adding new owner semantics.
    pub fn substring(column: &str, start: u32, length: Option<u32>) -> Self {
        let intent = SubstringTransformIntent::from_compatible_parts(column, start, length);
        Self::substring_from_intent_compatibility(&intent)
    }

    fn substring_from_intent_compatibility(intent: &SubstringTransformIntent) -> Self {
        let description = intent.description();
        Self::new(intent.type_name(), intent.column(), &description).with_params(intent.params())
    }

    /// Create a Concatenate transformation
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::nondeterministic_output,
            reason = "the compatibility model stores an unordered parameter map; canonical output owners sort its keys"
        )
    )]
    pub fn concatenate(columns: Vec<String>, separator: Option<String>) -> Self {
        // Tiger Style: Pre-allocate known capacity (max 2 inserts)
        let mut params = HashMap::with_capacity(2);
        // Format columns as JSON array for compatibility
        params.insert(
            "columns".to_string(),
            serde_json::to_string(&columns).unwrap_or_else(|_| {
                format!(
                    "[{}]",
                    columns
                        .iter()
                        .map(|c| format!("\"{c}\""))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            }),
        );
        if let Some(sep) = separator {
            params.insert("separator".to_string(), sep);
        }

        Self::new(
            "Concatenate",
            &columns.join(","),
            &format!("Concatenate columns: {}", columns.join(", ")),
        )
        .with_params(params)
    }

    /// Create a Split transformation
    pub fn split(column: &str, delimiter: &str, part_index: u32) -> Self {
        // Tiger Style: Assert preconditions to catch programming errors early
        debug_assert!(!column.is_empty(), "column name cannot be empty");
        debug_assert!(!delimiter.is_empty(), "delimiter cannot be empty");

        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(2);
        params.insert("delimiter".to_string(), delimiter.to_string());
        params.insert("part_index".to_string(), part_index.to_string());

        Self::new(
            "Split",
            column,
            &format!("Split '{column}' by '{delimiter}' and take part {part_index}"),
        )
        .with_params(params)
    }

    /// Create a Length transformation
    pub fn length(column: &str) -> Self {
        Self::new("Length", column, &format!("Get length of '{column}'"))
    }

    /// Create a Contains transformation
    pub fn contains(column: &str, value: &str) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("value".to_string(), value.to_string());

        Self::new(
            "Contains",
            column,
            &format!("Check if '{column}' contains '{value}'"),
        )
        .with_params(params)
    }

    /// Create a StartsWith transformation
    pub fn starts_with(column: &str, prefix: &str) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("prefix".to_string(), prefix.to_string());

        Self::new(
            "StartsWith",
            column,
            &format!("Check if '{column}' starts with '{prefix}'"),
        )
        .with_params(params)
    }

    /// Create an EndsWith transformation
    pub fn ends_with(column: &str, suffix: &str) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("suffix".to_string(), suffix.to_string());

        Self::new(
            "EndsWith",
            column,
            &format!("Check if '{column}' ends with '{suffix}'"),
        )
        .with_params(params)
    }

    /// Create a Round transformation
    pub fn round(column: &str, decimals: u32) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("decimals".to_string(), decimals.to_string());

        Self::new(
            "Round",
            column,
            &format!("Round '{column}' to {decimals} decimal places"),
        )
        .with_params(params)
    }

    /// Create an Abs transformation
    pub fn abs(column: &str) -> Self {
        Self::new("Abs", column, &format!("Get absolute value of '{column}'"))
    }

    /// Create a Floor transformation
    pub fn floor(column: &str) -> Self {
        Self::new("Floor", column, &format!("Floor value of '{column}'"))
    }

    /// Create a Ceil transformation
    pub fn ceil(column: &str) -> Self {
        Self::new("Ceil", column, &format!("Ceiling value of '{column}'"))
    }

    /// Create an Add transformation
    pub fn add(column: &str, value: f64) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("value".to_string(), value.to_string());

        Self::new("Add", column, &format!("Add {value} to '{column}'")).with_params(params)
    }

    /// Create a Subtract transformation
    pub fn subtract(column: &str, value: f64) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("value".to_string(), value.to_string());

        Self::new(
            "Subtract",
            column,
            &format!("Subtract {value} from '{column}'"),
        )
        .with_params(params)
    }

    /// Create a Multiply transformation
    pub fn multiply(column: &str, value: f64) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("value".to_string(), value.to_string());

        Self::new(
            "Multiply",
            column,
            &format!("Multiply '{column}' by {value}"),
        )
        .with_params(params)
    }

    /// Create a Divide transformation
    pub fn divide(column: &str, value: f64) -> Self {
        // Tiger Style: Assert preconditions to catch programming errors early
        debug_assert!(!column.is_empty(), "column name cannot be empty");
        debug_assert!(value != 0.0, "division by zero: value cannot be 0.0");

        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("value".to_string(), value.to_string());

        Self::new("Divide", column, &format!("Divide '{column}' by {value}")).with_params(params)
    }

    /// Create a ParseDate transformation
    pub fn parse_date(column: &str, format: &str) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("format".to_string(), format.to_string());

        Self::new(
            "ParseDate",
            column,
            &format!("Parse '{column}' as date with format '{format}'"),
        )
        .with_params(params)
    }

    /// Create a FormatDate transformation
    pub fn format_date(column: &str, format: &str) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("format".to_string(), format.to_string());

        Self::new(
            "FormatDate",
            column,
            &format!("Format '{column}' as date with format '{format}'"),
        )
        .with_params(params)
    }

    /// Create an ExtractYear transformation
    pub fn extract_year(column: &str) -> Self {
        Self::new(
            "ExtractYear",
            column,
            &format!("Extract year from '{column}'"),
        )
    }

    /// Create an ExtractMonth transformation
    pub fn extract_month(column: &str) -> Self {
        Self::new(
            "ExtractMonth",
            column,
            &format!("Extract month from '{column}'"),
        )
    }

    /// Create an ExtractDay transformation
    pub fn extract_day(column: &str) -> Self {
        Self::new(
            "ExtractDay",
            column,
            &format!("Extract day from '{column}'"),
        )
    }

    /// Create a RegexExtract transformation
    pub fn regex_extract(column: &str, pattern: &str, group_index: Option<u32>) -> Self {
        // Tiger Style: Assert preconditions to catch programming errors early
        debug_assert!(!column.is_empty(), "column name cannot be empty");
        debug_assert!(!pattern.is_empty(), "regex pattern cannot be empty");

        // Tiger Style: Pre-allocate known capacity (max 2 inserts)
        let mut params = HashMap::with_capacity(2);
        params.insert("pattern".to_string(), pattern.to_string());
        if let Some(index) = group_index {
            params.insert("group_index".to_string(), index.to_string());
        }

        Self::new(
            "RegexExtract",
            column,
            &format!("Extract from '{column}' using regex '{pattern}'"),
        )
        .with_params(params)
    }

    /// Create a RegexReplace transformation
    pub fn regex_replace(column: &str, pattern: &str, replacement: &str) -> Self {
        // Tiger Style: Assert preconditions to catch programming errors early
        debug_assert!(!column.is_empty(), "column name cannot be empty");
        debug_assert!(!pattern.is_empty(), "regex pattern cannot be empty");

        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(2);
        params.insert("pattern".to_string(), pattern.to_string());
        params.insert("replacement".to_string(), replacement.to_string());

        Self::new(
            "RegexReplace",
            column,
            &format!("Replace in '{column}' using regex '{pattern}'"),
        )
        .with_params(params)
    }

    /// Create a RegexValidate transformation
    pub fn regex_validate(column: &str, pattern: &str) -> Self {
        // Tiger Style: Assert preconditions to catch programming errors early
        debug_assert!(!column.is_empty(), "column name cannot be empty");
        debug_assert!(!pattern.is_empty(), "regex pattern cannot be empty");

        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("pattern".to_string(), pattern.to_string());

        Self::new(
            "RegexValidate",
            column,
            &format!("Validate '{column}' against regex '{pattern}'"),
        )
        .with_params(params)
    }

    /// Create a ConditionalReplace transformation
    pub fn conditional_replace(column: &str, condition: &str, value: &str) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("value".to_string(), value.to_string());

        Self::new(
            "ConditionalReplace",
            column,
            &format!("Replace '{column}' with '{value}' where {condition}"),
        )
        .with_where_clause(condition.to_string())
        .with_params(params)
    }

    /// Create a FillNull transformation
    pub fn fill_null(column: &str, fill_value: &str) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(1);
        params.insert("fill_value".to_string(), fill_value.to_string());

        Self::new(
            "FillNull",
            column,
            &format!("Fill null values in '{column}' with '{fill_value}'"),
        )
        .with_params(params)
    }

    /// Create a Filter transformation
    pub fn filter(condition: &str) -> Self {
        Self::new(
            "Filter",
            "", // Filter doesn't need a specific column
            &format!("Filter rows where {condition}"),
        )
        .with_where_clause(condition.to_string())
    }

    /// Create a Sort transformation
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::nondeterministic_output,
            reason = "the compatibility model stores an unordered parameter map; canonical output owners sort its keys"
        )
    )]
    pub fn sort(columns: Vec<String>, descending: Vec<bool>, nulls_last: bool) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(3);
        // Format columns as JSON array
        params.insert(
            "by".to_string(),
            serde_json::to_string(&columns).unwrap_or_else(|_| {
                format!(
                    "[{}]",
                    columns
                        .iter()
                        .map(|c| format!("\"{c}\""))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            }),
        );
        // Format descending as JSON array
        params.insert(
            "descending".to_string(),
            serde_json::to_string(&descending).unwrap_or_else(|_| {
                format!(
                    "[{}]",
                    descending
                        .iter()
                        .map(|b| b.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                )
            }),
        );
        params.insert("nulls_last".to_string(), nulls_last.to_string());

        Self::new(
            "Sort",
            "", // Sort doesn't need a specific column
            &format!("Sort by {}", columns.join(", ")),
        )
        .with_params(params)
    }

    /// Create a Deduplicate transformation
    pub fn deduplicate(subset: Option<Vec<String>>, keep: &str) -> Self {
        // Tiger Style: Pre-allocate known capacity (max 2 inserts)
        let mut params = HashMap::with_capacity(2);
        if let Some(cols) = subset {
            // Convert to JSON array format for compatibility with registry system
            params.insert(
                "subset".to_string(),
                serde_json::to_string(&cols).unwrap_or_else(|_| "[]".to_string()),
            );
        }
        params.insert("keep".to_string(), keep.to_string());

        Self::new(
            "Deduplicate",
            "", // Deduplicate doesn't need a specific column
            "Remove duplicate rows",
        )
        .with_params(params)
    }

    /// Create an Export transformation
    pub fn export(output_path: &str, format: &str, overwrite: bool) -> Self {
        // Tiger Style: Pre-allocate known capacity
        let mut params = HashMap::with_capacity(3);
        params.insert("output_path".to_string(), output_path.to_string());
        params.insert("format".to_string(), format.to_string());
        params.insert("overwrite".to_string(), overwrite.to_string());

        Self::new(
            "Export",
            "", // Export doesn't need a specific column
            &format!("Export to {output_path} ({format})"),
        )
        .with_params(params)
    }

    /// Create a ToInt transformation
    pub fn to_int(column: &str) -> Self {
        Self::new("ToInt", column, &format!("Convert '{column}' to integer"))
    }

    /// Create a ToFloat transformation
    pub fn to_float(column: &str) -> Self {
        Self::new("ToFloat", column, &format!("Convert '{column}' to float"))
    }

    /// Create a ToString transformation
    pub fn to_string(column: &str) -> Self {
        Self::new("ToString", column, &format!("Convert '{column}' to string"))
    }

    /// Create a ToDate transformation
    pub fn to_date(column: &str, format: Option<String>) -> Self {
        // Tiger Style: Pre-allocate known capacity (max 1 insert)
        let mut params = HashMap::with_capacity(1);
        if let Some(fmt) = format {
            params.insert("format".to_string(), fmt);
        }

        let transform = Self::new("ToDate", column, &format!("Convert '{column}' to date"));

        if params.is_empty() {
            transform
        } else {
            transform.with_params(params)
        }
    }

    /// Create a ToBoolean transformation
    pub fn to_boolean(column: &str) -> Self {
        Self::new(
            "ToBoolean",
            column,
            &format!("Convert '{column}' to boolean"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Transformation;

    const DEFAULT_INDEX: u32 = 0;
    const SUBSTRING_START: u32 = 1;
    const SUBSTRING_LENGTH: u32 = 3;
    const SPLIT_PART_INDEX: u32 = 2;
    const ROUND_DECIMALS: u32 = 2;
    const REGEX_GROUP_INDEX: u32 = 1;
    const ZERO_LENGTH: u32 = 0;
    const ZERO_DIVISOR: f64 = 0.0;
    const ADD_VALUE: f64 = 1.5;
    const SUBTRACT_VALUE: f64 = 2.5;
    const MULTIPLY_VALUE: f64 = 3.0;
    const DIVIDE_VALUE: f64 = 4.0;

    const TEXT_COLUMN: &str = "name";
    const DATE_COLUMN: &str = "created_at";
    const NUMBER_COLUMN: &str = "amount";
    const STATUS_COLUMN: &str = "status";
    const CONDITION: &str = "amount > 10";
    const EMPTY_COLUMN: &str = "";
    const EMPTY_DELIMITER: &str = "";
    const EMPTY_PATTERN: &str = "";
    const COMMA: &str = ",";
    const SPACE: &str = " ";
    const OLD_VALUE: &str = "old";
    const NEW_VALUE: &str = "new";
    const CONTAINS_VALUE: &str = "needle";
    const PREFIX: &str = "pre";
    const SUFFIX: &str = "suf";
    const DATE_FORMAT: &str = "%Y-%m-%d";
    const REGEX_PATTERN: &str = "([A-Z]+)";
    const REGEX_REPLACEMENT: &str = "redacted";
    const FILL_VALUE: &str = "unknown";
    const KEEP_FIRST: &str = "first";
    const KEEP_LAST: &str = "last";
    const OUTPUT_PATH: &str = "target/out.csv";
    const CSV_FORMAT: &str = "csv";
    const TRUE_TEXT: &str = "true";
    const ADD_VALUE_TEXT: &str = "1.5";
    const SUBTRACT_VALUE_TEXT: &str = "2.5";
    const MULTIPLY_VALUE_TEXT: &str = "3";
    const DIVIDE_VALUE_TEXT: &str = "4";
    const ROUND_DECIMALS_TEXT: &str = "2";
    const SUBSTRING_START_TEXT: &str = "1";
    const SUBSTRING_LENGTH_TEXT: &str = "3";
    const SPLIT_PART_INDEX_TEXT: &str = "2";
    const REGEX_GROUP_INDEX_TEXT: &str = "1";
    const CONCAT_COLUMNS_FIELD: &str = "first_name,last_name";
    const CONCAT_COLUMNS_JSON: &str = r#"["first_name","last_name"]"#;
    const SORT_COLUMNS_JSON: &str = r#"["last_name","first_name"]"#;
    const SORT_DESCENDING_JSON: &str = "[true,false]";
    const DEDUP_SUBSET_JSON: &str = r#"["email","phone"]"#;

    struct Expected<'a> {
        type_name: &'a str,
        column: &'a str,
        description: &'a str,
        params: &'a [(&'a str, &'a str)],
        where_clause: Option<&'a str>,
    }

    fn assert_factory_output(transform: Transformation, expected: Expected<'_>) {
        assert_eq!(transform.type_name.as_str(), expected.type_name);
        assert_eq!(transform.column, expected.column);
        assert_eq!(transform.description, expected.description);
        assert_eq!(transform.where_clause.as_deref(), expected.where_clause);
        assert!(transform.enabled);
        assert_eq!(transform.index, DEFAULT_INDEX);
        assert!(!transform.creates_new_column());
        assert!(transform.validate.is_none());
        assert!(transform.validate_config().is_ok());
        assert_params(&transform, expected.params);
    }

    fn assert_params(transform: &Transformation, expected_params: &[(&str, &str)]) {
        if expected_params.is_empty() {
            assert!(transform.params.is_none());
            return;
        }

        let params = transform.params.as_ref().expect("factory params");
        assert_eq!(params.len(), expected_params.len());
        for (key, value) in expected_params {
            assert_eq!(params.get(*key).map(String::as_str), Some(*value));
        }
    }

    #[test]
    fn string_factories_build_expected_transformations() {
        assert_factory_output(
            Transformation::replace(TEXT_COLUMN, OLD_VALUE, NEW_VALUE),
            Expected {
                type_name: "Replace",
                column: TEXT_COLUMN,
                description: "Replace 'old' with 'new' in 'name'",
                params: &[("from", OLD_VALUE), ("to", NEW_VALUE)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::trim(TEXT_COLUMN),
            Expected {
                type_name: "Trim",
                column: TEXT_COLUMN,
                description: "Trim whitespace from 'name'",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::upper_case(TEXT_COLUMN),
            Expected {
                type_name: "UpperCase",
                column: TEXT_COLUMN,
                description: "Convert 'name' to uppercase",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::lower_case(TEXT_COLUMN),
            Expected {
                type_name: "LowerCase",
                column: TEXT_COLUMN,
                description: "Convert 'name' to lowercase",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::capitalize(TEXT_COLUMN),
            Expected {
                type_name: "Capitalize",
                column: TEXT_COLUMN,
                description: "Capitalize 'name'",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::substring(TEXT_COLUMN, SUBSTRING_START, Some(SUBSTRING_LENGTH)),
            Expected {
                type_name: "Substring",
                column: TEXT_COLUMN,
                description: "Substring of 'name' from 1 for 3 characters",
                params: &[
                    ("start", SUBSTRING_START_TEXT),
                    ("length", SUBSTRING_LENGTH_TEXT),
                ],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::substring(TEXT_COLUMN, SUBSTRING_START, None),
            Expected {
                type_name: "Substring",
                column: TEXT_COLUMN,
                description: "Substring of 'name' from 1 to end",
                params: &[("start", SUBSTRING_START_TEXT)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::concatenate(
                vec!["first_name".to_string(), "last_name".to_string()],
                Some(SPACE.to_string()),
            ),
            Expected {
                type_name: "Concatenate",
                column: CONCAT_COLUMNS_FIELD,
                description: "Concatenate columns: first_name, last_name",
                params: &[("columns", CONCAT_COLUMNS_JSON), ("separator", SPACE)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::concatenate(
                vec!["first_name".to_string(), "last_name".to_string()],
                None,
            ),
            Expected {
                type_name: "Concatenate",
                column: CONCAT_COLUMNS_FIELD,
                description: "Concatenate columns: first_name, last_name",
                params: &[("columns", CONCAT_COLUMNS_JSON)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::split(TEXT_COLUMN, COMMA, SPLIT_PART_INDEX),
            Expected {
                type_name: "Split",
                column: TEXT_COLUMN,
                description: "Split 'name' by ',' and take part 2",
                params: &[("delimiter", COMMA), ("part_index", SPLIT_PART_INDEX_TEXT)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::length(TEXT_COLUMN),
            Expected {
                type_name: "Length",
                column: TEXT_COLUMN,
                description: "Get length of 'name'",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::contains(TEXT_COLUMN, CONTAINS_VALUE),
            Expected {
                type_name: "Contains",
                column: TEXT_COLUMN,
                description: "Check if 'name' contains 'needle'",
                params: &[("value", CONTAINS_VALUE)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::starts_with(TEXT_COLUMN, PREFIX),
            Expected {
                type_name: "StartsWith",
                column: TEXT_COLUMN,
                description: "Check if 'name' starts with 'pre'",
                params: &[("prefix", PREFIX)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::ends_with(TEXT_COLUMN, SUFFIX),
            Expected {
                type_name: "EndsWith",
                column: TEXT_COLUMN,
                description: "Check if 'name' ends with 'suf'",
                params: &[("suffix", SUFFIX)],
                where_clause: None,
            },
        );
    }

    #[test]
    fn numeric_date_and_regex_factories_build_expected_transformations() {
        assert_factory_output(
            Transformation::round(NUMBER_COLUMN, ROUND_DECIMALS),
            Expected {
                type_name: "Round",
                column: NUMBER_COLUMN,
                description: "Round 'amount' to 2 decimal places",
                params: &[("decimals", ROUND_DECIMALS_TEXT)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::abs(NUMBER_COLUMN),
            Expected {
                type_name: "Abs",
                column: NUMBER_COLUMN,
                description: "Get absolute value of 'amount'",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::floor(NUMBER_COLUMN),
            Expected {
                type_name: "Floor",
                column: NUMBER_COLUMN,
                description: "Floor value of 'amount'",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::ceil(NUMBER_COLUMN),
            Expected {
                type_name: "Ceil",
                column: NUMBER_COLUMN,
                description: "Ceiling value of 'amount'",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::add(NUMBER_COLUMN, ADD_VALUE),
            Expected {
                type_name: "Add",
                column: NUMBER_COLUMN,
                description: "Add 1.5 to 'amount'",
                params: &[("value", ADD_VALUE_TEXT)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::subtract(NUMBER_COLUMN, SUBTRACT_VALUE),
            Expected {
                type_name: "Subtract",
                column: NUMBER_COLUMN,
                description: "Subtract 2.5 from 'amount'",
                params: &[("value", SUBTRACT_VALUE_TEXT)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::multiply(NUMBER_COLUMN, MULTIPLY_VALUE),
            Expected {
                type_name: "Multiply",
                column: NUMBER_COLUMN,
                description: "Multiply 'amount' by 3",
                params: &[("value", MULTIPLY_VALUE_TEXT)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::divide(NUMBER_COLUMN, DIVIDE_VALUE),
            Expected {
                type_name: "Divide",
                column: NUMBER_COLUMN,
                description: "Divide 'amount' by 4",
                params: &[("value", DIVIDE_VALUE_TEXT)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::parse_date(DATE_COLUMN, DATE_FORMAT),
            Expected {
                type_name: "ParseDate",
                column: DATE_COLUMN,
                description: "Parse 'created_at' as date with format '%Y-%m-%d'",
                params: &[("format", DATE_FORMAT)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::format_date(DATE_COLUMN, DATE_FORMAT),
            Expected {
                type_name: "FormatDate",
                column: DATE_COLUMN,
                description: "Format 'created_at' as date with format '%Y-%m-%d'",
                params: &[("format", DATE_FORMAT)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::extract_year(DATE_COLUMN),
            Expected {
                type_name: "ExtractYear",
                column: DATE_COLUMN,
                description: "Extract year from 'created_at'",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::extract_month(DATE_COLUMN),
            Expected {
                type_name: "ExtractMonth",
                column: DATE_COLUMN,
                description: "Extract month from 'created_at'",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::extract_day(DATE_COLUMN),
            Expected {
                type_name: "ExtractDay",
                column: DATE_COLUMN,
                description: "Extract day from 'created_at'",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::regex_extract(TEXT_COLUMN, REGEX_PATTERN, Some(REGEX_GROUP_INDEX)),
            Expected {
                type_name: "RegexExtract",
                column: TEXT_COLUMN,
                description: "Extract from 'name' using regex '([A-Z]+)'",
                params: &[
                    ("pattern", REGEX_PATTERN),
                    ("group_index", REGEX_GROUP_INDEX_TEXT),
                ],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::regex_extract(TEXT_COLUMN, REGEX_PATTERN, None),
            Expected {
                type_name: "RegexExtract",
                column: TEXT_COLUMN,
                description: "Extract from 'name' using regex '([A-Z]+)'",
                params: &[("pattern", REGEX_PATTERN)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::regex_replace(TEXT_COLUMN, REGEX_PATTERN, REGEX_REPLACEMENT),
            Expected {
                type_name: "RegexReplace",
                column: TEXT_COLUMN,
                description: "Replace in 'name' using regex '([A-Z]+)'",
                params: &[
                    ("pattern", REGEX_PATTERN),
                    ("replacement", REGEX_REPLACEMENT),
                ],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::regex_validate(TEXT_COLUMN, REGEX_PATTERN),
            Expected {
                type_name: "RegexValidate",
                column: TEXT_COLUMN,
                description: "Validate 'name' against regex '([A-Z]+)'",
                params: &[("pattern", REGEX_PATTERN)],
                where_clause: None,
            },
        );
    }

    #[test]
    fn data_and_cast_factories_build_expected_transformations() {
        assert_factory_output(
            Transformation::conditional_replace(STATUS_COLUMN, CONDITION, NEW_VALUE),
            Expected {
                type_name: "ConditionalReplace",
                column: STATUS_COLUMN,
                description: "Replace 'status' with 'new' where amount > 10",
                params: &[("value", NEW_VALUE)],
                where_clause: Some(CONDITION),
            },
        );
        assert_factory_output(
            Transformation::fill_null(STATUS_COLUMN, FILL_VALUE),
            Expected {
                type_name: "FillNull",
                column: STATUS_COLUMN,
                description: "Fill null values in 'status' with 'unknown'",
                params: &[("fill_value", FILL_VALUE)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::filter(CONDITION),
            Expected {
                type_name: "Filter",
                column: EMPTY_COLUMN,
                description: "Filter rows where amount > 10",
                params: &[],
                where_clause: Some(CONDITION),
            },
        );
        assert_factory_output(
            Transformation::sort(
                vec!["last_name".to_string(), "first_name".to_string()],
                vec![true, false],
                true,
            ),
            Expected {
                type_name: "Sort",
                column: EMPTY_COLUMN,
                description: "Sort by last_name, first_name",
                params: &[
                    ("by", SORT_COLUMNS_JSON),
                    ("descending", SORT_DESCENDING_JSON),
                    ("nulls_last", TRUE_TEXT),
                ],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::deduplicate(
                Some(vec!["email".to_string(), "phone".to_string()]),
                KEEP_FIRST,
            ),
            Expected {
                type_name: "Deduplicate",
                column: EMPTY_COLUMN,
                description: "Remove duplicate rows",
                params: &[("subset", DEDUP_SUBSET_JSON), ("keep", KEEP_FIRST)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::deduplicate(None, KEEP_LAST),
            Expected {
                type_name: "Deduplicate",
                column: EMPTY_COLUMN,
                description: "Remove duplicate rows",
                params: &[("keep", KEEP_LAST)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::export(OUTPUT_PATH, CSV_FORMAT, true),
            Expected {
                type_name: "Export",
                column: EMPTY_COLUMN,
                description: "Export to target/out.csv (csv)",
                params: &[
                    ("output_path", OUTPUT_PATH),
                    ("format", CSV_FORMAT),
                    ("overwrite", TRUE_TEXT),
                ],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::to_int(NUMBER_COLUMN),
            Expected {
                type_name: "ToInt",
                column: NUMBER_COLUMN,
                description: "Convert 'amount' to integer",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::to_float(NUMBER_COLUMN),
            Expected {
                type_name: "ToFloat",
                column: NUMBER_COLUMN,
                description: "Convert 'amount' to float",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::to_string(NUMBER_COLUMN),
            Expected {
                type_name: "ToString",
                column: NUMBER_COLUMN,
                description: "Convert 'amount' to string",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::to_date(DATE_COLUMN, Some(DATE_FORMAT.to_string())),
            Expected {
                type_name: "ToDate",
                column: DATE_COLUMN,
                description: "Convert 'created_at' to date",
                params: &[("format", DATE_FORMAT)],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::to_date(DATE_COLUMN, None),
            Expected {
                type_name: "ToDate",
                column: DATE_COLUMN,
                description: "Convert 'created_at' to date",
                params: &[],
                where_clause: None,
            },
        );
        assert_factory_output(
            Transformation::to_boolean(STATUS_COLUMN),
            Expected {
                type_name: "ToBoolean",
                column: STATUS_COLUMN,
                description: "Convert 'status' to boolean",
                params: &[],
                where_clause: None,
            },
        );
    }

    #[test]
    fn column_factory_with_missing_column_fails_validation() {
        let transform = Transformation::trim(EMPTY_COLUMN);

        let error = transform
            .validate_config()
            .expect_err("empty column should fail validation");

        assert!(error.to_string().contains("Column name cannot be empty"));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "length must be > 0")]
    fn substring_rejects_zero_length_in_debug() {
        let _ = Transformation::substring(TEXT_COLUMN, SUBSTRING_START, Some(ZERO_LENGTH));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "delimiter cannot be empty")]
    fn split_rejects_empty_delimiter_in_debug() {
        let _ = Transformation::split(TEXT_COLUMN, EMPTY_DELIMITER, SPLIT_PART_INDEX);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "division by zero")]
    fn divide_rejects_zero_divisor_in_debug() {
        let _ = Transformation::divide(NUMBER_COLUMN, ZERO_DIVISOR);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "regex pattern cannot be empty")]
    fn regex_extract_rejects_empty_pattern_in_debug() {
        let _ = Transformation::regex_extract(TEXT_COLUMN, EMPTY_PATTERN, None);
    }
}
