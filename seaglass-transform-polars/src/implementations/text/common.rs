//! Functional core: shared utilities and constants for string ops

type HashMap<K, V> = std::collections::HashMap<K, V>;

// Static string constants to reduce allocations
pub const PARAM_FROM: &str = "from";
pub const PARAM_TO: &str = "to";
pub const PARAM_DELIMITER: &str = "delimiter";
pub const PARAM_INDEX: &str = "index";
pub const PARAM_START: &str = "start";
pub const PARAM_LENGTH: &str = "length";
pub const PARAM_SUBSTRING: &str = "substring";
pub const PARAM_PREFIX: &str = "prefix";
pub const PARAM_SUFFIX: &str = "suffix";

/// Treat a null column as an all-null text column before a text operation.
///
/// A SQL `NULL` or other `Null` dtype has no text operations of its own. Cast it to
/// String at the map boundary so `UpperCase`, `Trim`, regex steps, and padding produce
/// an all-null text result; other dtypes pass through unchanged.
pub fn text_source(column_name: &str) -> polars::prelude::Expr {
    let _name = column_name.to_string();
    polars::prelude::col(column_name).map(
        move |column| {
            if matches!(column.dtype(), polars::prelude::DataType::Null) {
                return column.cast(&polars::prelude::DataType::String);
            }
            Ok(column)
        },
        |_, field| {
            let dtype = if matches!(field.dtype(), polars::prelude::DataType::Null) {
                polars::prelude::DataType::String
            } else {
                field.dtype().clone()
            };
            Ok(polars::prelude::Field::new(field.name().clone(), dtype))
        },
    )
}

/// Reject parameter keys the transformation does not declare.
pub fn reject_unknown_text_params(
    params: &HashMap<String, String>,
    allowed: &[&str],
) -> Result<(), seaglass_types::errors::ParamValidationError> {
    if let Some(key) = params
        .keys()
        .find(|key| !allowed.contains(&key.as_str()))
    {
        return Err(seaglass_types::errors::ParamValidationError::InvalidParameter {
            parameter: key.clone(),
            message: "unknown parameter".to_string(),
        });
    }
    Ok(())
}

const NON_ALPHANUMERIC_PATTERN: &str = r"[^\p{Alphabetic}\p{M}\p{Nd}]+";
const WHITESPACE_NORMALIZE_PATTERN: &str = r"\s+";

pub type RegexCacheResult = Result<&'static regex::Regex, &'static regex::Error>;

fn compile_regex(pattern: &str) -> Result<regex::Regex, regex::Error> {
    regex::Regex::new(pattern)
}

// Cached regex patterns for performance.
pub mod regex_cache {
    static NON_ALPHANUMERIC: std::sync::OnceLock<Result<regex::Regex, regex::Error>> =
        std::sync::OnceLock::new();
    static WHITESPACE_NORMALIZE: std::sync::OnceLock<Result<regex::Regex, regex::Error>> =
        std::sync::OnceLock::new();

    pub fn non_alphanumeric() -> super::RegexCacheResult {
        NON_ALPHANUMERIC
            .get_or_init(|| super::compile_regex(super::NON_ALPHANUMERIC_PATTERN))
            .as_ref()
    }

    pub fn whitespace_normalize() -> super::RegexCacheResult {
        WHITESPACE_NORMALIZE
            .get_or_init(|| super::compile_regex(super::WHITESPACE_NORMALIZE_PATTERN))
            .as_ref()
    }
}

pub struct StringExample<'a> {
    pub input: &'a str,
    pub output: &'a str,
    pub params: Vec<(&'a str, &'a str)>,
    pub description: &'a str,
}

pub struct SimpleStringExample<'a> {
    pub input: &'a str,
    pub output: &'a str,
    pub description: &'a str,
}

/// Helper function to create a string example with parameters
pub fn create_example(request: StringExample<'_>) -> crate::registry::Example {
    let mut param_map = HashMap::with_capacity(request.params.len());
    for (key, value) in request.params {
        param_map.insert(key.to_string(), value.to_string());
    }

    crate::registry::Example {
        input: request.input.to_string(),
        params: param_map,
        output: request.output.to_string(),
        description: Some(request.description.to_string()),
    }
}

/// Helper function to create a simple example without parameters
pub fn create_simple_example(request: SimpleStringExample<'_>) -> crate::registry::Example {
    crate::registry::Example {
        input: request.input.to_string(),
        params: HashMap::new(),
        output: request.output.to_string(),
        description: Some(request.description.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INVALID_REGEX_PATTERN: &str = "(";

    #[test]
    fn compile_regex_accepts_cached_patterns() {
        assert!(compile_regex(NON_ALPHANUMERIC_PATTERN).is_ok());
        assert!(compile_regex(WHITESPACE_NORMALIZE_PATTERN).is_ok());
    }

    #[test]
    fn compile_regex_rejects_malformed_pattern() {
        assert!(compile_regex(INVALID_REGEX_PATTERN).is_err());
    }

    #[test]
    fn create_example_preserves_parameter_map() {
        let example = create_example(StringExample {
            input: "Hello World",
            output: "Hello Rust",
            params: vec![("from", "World"), ("to", "Rust")],
            description: "Replace World with Rust",
        });

        assert_eq!(example.params.get("from"), Some(&"World".to_string()));
        assert_eq!(example.params.get("to"), Some(&"Rust".to_string()));
    }

    #[test]
    fn create_simple_example_has_no_parameters() {
        let example = create_simple_example(SimpleStringExample {
            input: "hello",
            output: "HELLO",
            description: "Convert to uppercase",
        });

        assert!(example.params.is_empty());
    }
}
