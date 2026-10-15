//! Functional core: function metadata registry for autocomplete and documentation.
//!
//! Provides `FunctionSignature` descriptions for the SQL language surface used by
//! Seaglass. This registry is broader than the current Polars-backed translator:
//! some entries are available only in specific adapters or remain planned.

const FUNCTION_REGISTRY_CAPACITY: usize = 100;

type SignatureMap = std::collections::HashMap<String, FunctionSignature>;

/// Metadata describing a built-in function's signature.
#[derive(Debug, Clone)]
pub struct FunctionSignature {
    pub name: String,
    pub arg_count: usize,
    pub description: String,
}

/// Return metadata for all built-in functions.
///
/// Tiger Style: Fixed capacity pre-allocated from known function count.
pub fn all_functions() -> SignatureMap {
    let mut map = SignatureMap::with_capacity(FUNCTION_REGISTRY_CAPACITY);

    all_functions_add_null_checks(&mut map);
    all_functions_add_string_functions(&mut map);
    all_functions_add_numeric_functions(&mut map);
    all_functions_add_aggregate_functions(&mut map);
    all_functions_add_date_functions(&mut map);
    all_functions_add_type_functions(&mut map);
    all_functions_add_conditional_functions(&mut map);
    all_functions_add_validation_functions(&mut map);
    all_functions_add_pattern_functions(&mut map);
    all_functions_add_window_functions(&mut map);

    map
}

/// Add null check functions to the registry
fn all_functions_add_null_checks(map: &mut SignatureMap) {
    let entries = [
        ("is_null", 1, "Check if value is null"),
        ("is_not_null", 1, "Check if value is not null"),
    ];
    all_functions_insert_entries(map, &entries);
}

/// Add string functions to the registry
fn all_functions_add_string_functions(map: &mut SignatureMap) {
    let entries = [
        ("length", 1, "Get string length"),
        ("upper", 1, "Convert to uppercase"),
        ("lower", 1, "Convert to lowercase"),
        ("trim", 1, "Trim whitespace from both ends"),
        ("ltrim", 1, "Trim whitespace from left"),
        ("rtrim", 1, "Trim whitespace from right"),
        ("substring", 3, "Extract substring (string, start, length)"),
        ("replace", 3, "Replace occurrences (string, from, to)"),
        ("split", 2, "Split string by delimiter"),
        ("concat", 2, "Concatenate strings"),
    ];
    all_functions_insert_entries(map, &entries);
}

/// Add numeric functions to the registry
fn all_functions_add_numeric_functions(map: &mut SignatureMap) {
    let entries = [
        ("abs", 1, "Absolute value"),
        ("round", 2, "Round to decimal places"),
        ("floor", 1, "Round down to integer"),
        ("ceil", 1, "Round up to integer"),
        ("sqrt", 1, "Square root"),
        ("power", 2, "Raise to power"),
        ("log", 1, "Natural logarithm"),
    ];
    all_functions_insert_entries(map, &entries);
}

/// Add aggregate functions to the registry
fn all_functions_add_aggregate_functions(map: &mut SignatureMap) {
    let entries = [
        ("count", 1, "Count non-null values"),
        ("sum", 1, "Sum of values"),
        ("avg", 1, "Average of values"),
        ("min", 1, "Minimum value"),
        ("max", 1, "Maximum value"),
        ("stddev", 1, "Standard deviation"),
        ("variance", 1, "Variance"),
        ("median", 1, "Median value"),
        ("mode", 1, "Most frequent value"),
        ("percentile", 2, "Percentile value"),
        ("quartile", 2, "Quartile value"),
        ("count_distinct", 1, "Count distinct values"),
        ("count_null", 1, "Count null values"),
        ("null_rate", 1, "Percentage of null values"),
        ("corr", 2, "Correlation coefficient"),
        ("covar", 2, "Covariance"),
    ];
    debug_assert!(entries.iter().all(|(name, _, _)| !name.is_empty()));
    debug_assert!(entries
        .iter()
        .all(|(_, _, description)| !description.is_empty()));
    all_functions_insert_entries(map, &entries);
}

/// Add date functions to the registry
fn all_functions_add_date_functions(map: &mut SignatureMap) {
    let entries = [
        ("year", 1, "Extract year"),
        ("month", 1, "Extract month"),
        ("day", 1, "Extract day"),
        ("hour", 1, "Extract hour"),
        ("minute", 1, "Extract minute"),
        ("second", 1, "Extract second"),
        ("date_diff", 2, "Difference between dates"),
        ("date_add", 2, "Add interval to date"),
        ("now", 0, "Current timestamp"),
        ("today", 0, "Current date"),
    ];
    all_functions_insert_entries(map, &entries);
}

/// Add type conversion and checking functions to the registry
fn all_functions_add_type_functions(map: &mut SignatureMap) {
    let entries = [
        ("to_int", 1, "Convert to integer"),
        ("to_float", 1, "Convert to float"),
        ("to_string", 1, "Convert to string"),
        ("to_date", 1, "Convert to date"),
        ("to_datetime", 1, "Convert to datetime"),
        ("to_boolean", 1, "Convert to boolean"),
        ("try_cast", 2, "Safe type conversion"),
        ("is_date", 1, "Check if value is a valid date"),
        ("is_datetime", 1, "Check if value is a valid datetime"),
        ("is_boolean", 1, "Check if value is boolean"),
    ];
    all_functions_insert_entries(map, &entries);
}

/// Add conditional functions to the registry
fn all_functions_add_conditional_functions(map: &mut SignatureMap) {
    let entries = [
        ("coalesce", 2, "Return first non-null value"),
        ("if", 3, "Conditional: if(condition, then, else)"),
        ("nullif", 2, "Return null if values equal"),
        ("nvl", 2, "Return alternative if null"),
        ("ifnull", 2, "Return alternative if null"),
    ];
    all_functions_insert_entries(map, &entries);
}

/// Add validation functions to the registry
fn all_functions_add_validation_functions(map: &mut SignatureMap) {
    let entries = [
        ("is_email", 1, "Check if value is a valid email"),
        ("is_phone", 1, "Check if value is a valid phone number"),
        ("is_url", 1, "Check if value is a valid URL"),
        ("is_uuid", 1, "Check if value is a valid UUID"),
        ("is_numeric", 1, "Check if value is numeric"),
        ("is_alpha", 1, "Check if value is alphabetic"),
        ("is_alphanumeric", 1, "Check if value is alphanumeric"),
    ];
    all_functions_insert_entries(map, &entries);
}

/// Add pattern matching functions to the registry
fn all_functions_add_pattern_functions(map: &mut SignatureMap) {
    let entries = [
        ("regex_extract", 2, "Extract regex match"),
        ("regex_match", 2, "Check regex match"),
        ("regex_replace", 3, "Replace regex matches"),
        ("regex_split", 2, "Split by regex"),
        ("fuzzy_match", 2, "Fuzzy string match"),
        ("similarity_score", 2, "String similarity score"),
        ("soundex", 1, "Soundex phonetic encoding"),
        ("levenshtein", 2, "Levenshtein edit distance"),
    ];
    all_functions_insert_entries(map, &entries);
}

/// Add window functions to the registry
fn all_functions_add_window_functions(map: &mut SignatureMap) {
    let entries = [
        ("row_number", 0, "Row number in partition"),
        ("rank", 0, "Rank with gaps"),
        ("dense_rank", 0, "Rank without gaps"),
        ("lag", 2, "Previous row value"),
        ("lead", 2, "Next row value"),
        ("first_value", 1, "First value in partition"),
        ("last_value", 1, "Last value in partition"),
        ("nth_value", 2, "Nth value in partition"),
        ("cum_sum", 1, "Cumulative sum"),
        ("cum_min", 1, "Cumulative minimum"),
        ("cum_max", 1, "Cumulative maximum"),
        ("cum_count", 1, "Cumulative count"),
    ];
    all_functions_insert_entries(map, &entries);
}

/// Helper to insert function entries into the map
fn all_functions_insert_entries(map: &mut SignatureMap, entries: &[(&str, usize, &str)]) {
    for &(name, arg_count, description) in entries {
        map.insert(
            name.to_string(),
            FunctionSignature {
                name: name.to_string(),
                arg_count,
                description: description.to_string(),
            },
        );
    }
}
