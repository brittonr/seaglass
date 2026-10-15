//! Functional core: string manipulation utilities
//!
//! This module provides legacy string manipulation compatibility helpers.
//!
//! Validation WHERE/expression dependency extraction is owned by
//! `seaglass_kernel::validation::extract_where_clause_columns`; the matching
//! function here remains a `seaglass_types::string_utils` compatibility shim.

use std::collections::HashMap;

const CSV_WRAPPER_QUOTE_COUNT: usize = 2;
const TITLE_CASE_EXTRA_CAPACITY_BYTES: usize = 10;
const MIN_DELIMITED_VALUE_COUNT: usize = 1;
const MIN_KEY_VALUE_PAIR_COUNT: usize = 1;
const IDENTIFIER_PREFIX_LENGTH: usize = 1;
const THOUSANDS_SEPARATOR_GROUP_SIZE: usize = 3;
const DECIMAL_POINT_LENGTH: usize = 1;
const ELLIPSIS: &str = "...";

/// String manipulation utilities
pub struct StringUtils;

impl StringUtils {
    /// Normalize whitespace by replacing multiple spaces/tabs/newlines with single spaces
    pub fn normalize_whitespace(text: &str) -> String {
        use regex::Regex;
        use std::sync::OnceLock;

        static WHITESPACE_REGEX: OnceLock<Option<Regex>> = OnceLock::new();
        let Some(regex) = WHITESPACE_REGEX
            .get_or_init(|| Regex::new(r"\s+").ok())
            .as_ref()
        else {
            return text.split_whitespace().collect::<Vec<_>>().join(" ");
        };

        regex.replace_all(text.trim(), " ").to_string()
    }

    /// Escape text for safe CSV output
    pub fn escape_for_csv(text: &str) -> String {
        let has_comma = text.contains(',');
        let has_quote = text.contains('"');
        let has_line_feed = text.contains('\n');
        let has_carriage_return = text.contains('\r');
        let needs_csv_escaping = has_comma || has_quote || has_line_feed || has_carriage_return;
        if !needs_csv_escaping {
            return text.to_string();
        }

        let escaped_quote_count = text.matches('"').count();
        let escaped_text_capacity_bytes = text.len().saturating_add(escaped_quote_count);
        let result_capacity_bytes =
            escaped_text_capacity_bytes.saturating_add(CSV_WRAPPER_QUOTE_COUNT);
        let mut result = String::with_capacity(result_capacity_bytes);
        result.push('"');
        result.push_str(&text.replace('"', "\"\""));
        result.push('"');
        result
    }

    /// Sanitize a string to be used as a valid identifier (column name, variable name, etc.)
    pub fn sanitize_identifier(name: &str) -> String {
        use regex::Regex;
        use std::sync::OnceLock;

        static IDENTIFIER_REGEX: OnceLock<Option<Regex>> = OnceLock::new();
        let sanitized = if let Some(regex) = IDENTIFIER_REGEX
            .get_or_init(|| Regex::new(r"[^a-zA-Z0-9_]").ok())
            .as_ref()
        {
            regex.replace_all(name.trim(), "_").to_string()
        } else {
            name.trim()
                .chars()
                .map(|ch| {
                    if ch.is_ascii_alphanumeric() || ch == '_' {
                        ch
                    } else {
                        '_'
                    }
                })
                .collect()
        };

        // Check for empty first, then ensure it starts with a letter or underscore
        if sanitized.is_empty() {
            "unnamed".to_string()
        } else if sanitized.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            // Prepend underscore if starts with a digit
            let mut result =
                String::with_capacity(sanitized.len().saturating_add(IDENTIFIER_PREFIX_LENGTH));
            result.push('_');
            result.push_str(&sanitized);
            result
        } else {
            sanitized
        }
    }

    /// Truncate text with ellipsis if it exceeds max length
    pub fn truncate_with_ellipsis(text: &str, maximum_length: u32) -> String {
        if maximum_length == 0 {
            return if text.is_empty() {
                String::new()
            } else {
                ELLIPSIS.to_string()
            };
        }

        let max_len = match usize::try_from(maximum_length) {
            Ok(max_len) => max_len,
            Err(_) => return text.to_string(),
        };

        if text.chars().count() <= max_len {
            return text.to_string();
        }

        let ellipsis_char_count = ELLIPSIS.chars().count();
        let visible_char_count = max_len.saturating_sub(ellipsis_char_count);
        let mut truncated = String::with_capacity(max_len);
        for (i, ch) in text.chars().enumerate() {
            if i >= visible_char_count {
                break;
            }
            truncated.push(ch);
        }
        truncated.push_str(ELLIPSIS);
        truncated
    }

    /// Convert text to title case (first letter of each word capitalized)
    pub fn to_title_case(text: &str) -> String {
        // Pre-calculate capacity: same as input length plus some extra for uppercase expansion
        let mut result =
            String::with_capacity(text.len().saturating_add(TITLE_CASE_EXTRA_CAPACITY_BYTES));
        let mut is_first_word = true;

        for word in text.split_whitespace() {
            if !is_first_word {
                result.push(' ');
            }
            is_first_word = false;

            let mut chars = word.chars();
            if let Some(first) = chars.next() {
                result.extend(first.to_uppercase());
                for ch in chars {
                    result.extend(ch.to_lowercase());
                }
            }
        }

        result
    }

    /// Remove all non-alphanumeric characters except spaces
    pub fn remove_special_chars(text: &str) -> String {
        text.chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect()
    }

    /// Parse delimited values into a vector, respecting quoted strings
    pub fn parse_delimited_values(text: &str, delimiter: char) -> Vec<String> {
        // Estimate number of values based on delimiter count + 1
        let estimated_values = text
            .chars()
            .filter(|&c| c == delimiter)
            .count()
            .saturating_add(MIN_DELIMITED_VALUE_COUNT);
        let mut values = Vec::with_capacity(estimated_values);
        let average_field_length_bytes = text
            .len()
            .checked_div(estimated_values)
            .unwrap_or(text.len());
        let mut current = String::with_capacity(average_field_length_bytes);
        let mut is_in_quotes = false;

        for ch in text.chars() {
            match ch {
                '"' => {
                    is_in_quotes = !is_in_quotes;
                    current.push(ch);
                }
                ch if ch == delimiter && !is_in_quotes => {
                    values.push(current.trim().to_string());
                    current.clear();
                }
                _ => {
                    current.push(ch);
                }
            }
        }

        if !current.is_empty() || !values.is_empty() {
            values.push(current.trim().to_string());
        }

        values
    }

    /// Clean column name by removing backticks and normalizing
    pub fn clean_column_name(name: &str) -> String {
        // Tiger Style: Decompose compound condition with early returns
        if name.len() <= 1 {
            return Self::normalize_whitespace(name);
        }
        if !name.starts_with('`') {
            return Self::normalize_whitespace(name);
        }
        if !name.ends_with('`') {
            return Self::normalize_whitespace(name);
        }

        let cleaned = strip_wrapping_character(name, '`');
        Self::normalize_whitespace(cleaned)
    }

    /// Convert snake_case to Title Case
    pub fn snake_case_to_title(snake_case: &str) -> String {
        snake_case
            .split('_')
            .map(Self::to_title_case)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Convert Title Case to snake_case
    pub fn title_to_snake_case(title: &str) -> String {
        use regex::Regex;
        use std::sync::OnceLock;

        static SNAKE_CASE_REGEX: OnceLock<Option<Regex>> = OnceLock::new();
        if let Some(regex) = SNAKE_CASE_REGEX
            .get_or_init(|| Regex::new(r"[^a-zA-Z0-9]+").ok())
            .as_ref()
        {
            return regex
                .replace_all(&title.to_lowercase(), "_")
                .trim_matches('_')
                .to_string();
        }

        title
            .to_lowercase()
            .chars()
            .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
            .collect::<String>()
            .trim_matches('_')
            .to_string()
    }

    /// Check if a string is a valid email format (basic check)
    pub fn is_valid_email_format(email: &str) -> bool {
        use regex::Regex;
        use std::sync::OnceLock;

        static EMAIL_REGEX: OnceLock<Option<Regex>> = OnceLock::new();
        let Some(regex) = EMAIL_REGEX
            .get_or_init(|| Regex::new(r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$").ok())
            .as_ref()
        else {
            return false;
        };

        regex.is_match(email)
    }

    /// Extract key-value pairs from a string in "key=value,key2=value2" format
    pub fn parse_key_value_pairs(
        text: &str,
        pair_delimiter: char,
        kv_delimiter: char,
    ) -> HashMap<String, String> {
        let estimated_pairs = text
            .chars()
            .filter(|&c| c == pair_delimiter)
            .count()
            .saturating_add(MIN_KEY_VALUE_PAIR_COUNT);
        let mut map = HashMap::with_capacity(estimated_pairs);

        for pair in text.split(pair_delimiter) {
            let pair = pair.trim();
            if let Some(eq_pos) = pair.find(kv_delimiter) {
                let key = pair[..eq_pos].trim().to_string();
                let value_start = eq_pos.saturating_add(kv_delimiter.len_utf8());
                let value = pair[value_start..].trim().to_string();
                if !key.is_empty() {
                    map.insert(key, value);
                }
            }
        }

        map
    }

    /// Format a number with thousands separators
    pub fn format_number_with_separators(number: &str, separator: char) -> String {
        if number.parse::<f64>().is_ok() {
            let parts: Vec<&str> = number.split('.').collect();
            let integer_part = parts[0];

            let estimated_capacity_bytes = integer_part
                .len()
                .saturating_add(integer_part.len() / THOUSANDS_SEPARATOR_GROUP_SIZE);
            let formatted_integer = integer_part
                .chars()
                .rev()
                .enumerate()
                .fold(
                    String::with_capacity(estimated_capacity_bytes),
                    |mut acc, (i, ch)| {
                        if i > 0 && i % THOUSANDS_SEPARATOR_GROUP_SIZE == 0 {
                            acc.push(separator);
                        }
                        acc.push(ch);
                        acc
                    },
                )
                .chars()
                .rev()
                .collect::<String>();

            if parts.len() > 1 {
                let result_capacity_bytes = formatted_integer
                    .len()
                    .saturating_add(DECIMAL_POINT_LENGTH)
                    .saturating_add(parts[1].len());
                let mut result = String::with_capacity(result_capacity_bytes);
                result.push_str(&formatted_integer);
                result.push('.');
                result.push_str(parts[1]);
                result
            } else {
                formatted_integer
            }
        } else {
            number.to_string()
        }
    }

    /// Generate a slug from text (URL-friendly version)
    pub fn to_slug(text: &str) -> String {
        use regex::Regex;
        use std::sync::OnceLock;

        static SLUG_REGEX: OnceLock<Option<Regex>> = OnceLock::new();
        let lowercase_text = text.to_lowercase();
        let slug = if let Some(regex) = SLUG_REGEX
            .get_or_init(|| Regex::new(r"[^a-zA-Z0-9\-]").ok())
            .as_ref()
        {
            regex.replace_all(&lowercase_text, "-").to_string()
        } else {
            lowercase_text
                .chars()
                .map(|ch| {
                    if ch.is_ascii_alphanumeric() || ch == '-' {
                        ch
                    } else {
                        '-'
                    }
                })
                .collect()
        };
        let slug = slug.trim_matches('-').to_string();

        static MULTI_DASH_REGEX: OnceLock<Option<Regex>> = OnceLock::new();
        if let Some(multi_dash_regex) = MULTI_DASH_REGEX
            .get_or_init(|| Regex::new(r"-+").ok())
            .as_ref()
        {
            return multi_dash_regex.replace_all(&slug, "-").to_string();
        }

        let mut collapsed = String::with_capacity(slug.len());
        let mut is_previous_dash = false;
        for ch in slug.chars() {
            if ch == '-' {
                if is_previous_dash {
                    continue;
                }
                is_previous_dash = true;
                collapsed.push(ch);
                continue;
            }
            is_previous_dash = false;
            collapsed.push(ch);
        }
        collapsed
    }
}

/// Macro for creating parameter maps with string keys and values
#[macro_export]
macro_rules! param_map {
    ($($key:expr => $value:expr),* $(,)?) => {
        {
            let mut map = std::collections::HashMap::new();
            $(
                map.insert($key.to_string(), $value.to_string());
            )*
            map
        }
    };
}

/// Compatibility shim for legacy `seaglass_types::string_utils` imports.
///
/// New production callers should import
/// `seaglass_kernel::validation::extract_where_clause_columns` directly.
pub fn extract_where_clause_columns(where_clause: &str) -> std::collections::HashSet<String> {
    seaglass_kernel::validation::extract_where_clause_columns(where_clause)
        .into_iter()
        .collect()
}

fn strip_wrapping_character(value: &str, delimiter: char) -> &str {
    value
        .strip_prefix(delimiter)
        .and_then(|trimmed| trimmed.strip_suffix(delimiter))
        .unwrap_or(value)
}

/// Macro for creating string vectors from string literals
#[macro_export]
macro_rules! string_vec {
    ($($str:expr),* $(,)?) => {
        vec![$($str.to_string()),*]
    };
}

#[cfg(test)]
mod tests {
    use super::{extract_where_clause_columns, strip_wrapping_character, StringUtils};

    const ZERO_TRUNCATE_LIMIT: u32 = 0;
    const SHORT_TRUNCATE_LIMIT: u32 = 8;
    const COMMA_DELIMITER: char = ',';
    const EQUALS_DELIMITER: char = '=';
    const BACKTICK_DELIMITER: char = '`';
    const CSV_ESCAPED_TEXT: &str = "alpha,\"beta\"\n";
    const CSV_ESCAPED_EXPECTED: &str = "\"alpha,\"\"beta\"\"\n\"";
    const CSV_PLAIN_TEXT: &str = "alpha";
    const DIRTY_IDENTIFIER: &str = " 123 total-% ";
    const SANITIZED_IDENTIFIER: &str = "_123_total__";
    const TITLE_TEXT: &str = "hello RUST world";
    const TITLE_EXPECTED: &str = "Hello Rust World";
    const SPECIAL_TEXT: &str = "alpha! beta_ 123";
    const SPECIAL_EXPECTED: &str = "alpha beta 123";
    const DELIMITED_TEXT: &str = "alpha, \"beta,gamma\", delta";
    const CLEAN_COLUMN: &str = "`  customer   name  `";
    const CLEAN_COLUMN_EXPECTED: &str = "customer name";
    const SNAKE_TEXT: &str = "customer_id";
    const SNAKE_TITLE_EXPECTED: &str = "Customer Id";
    const TITLE_SNAKE_TEXT: &str = "Customer ID";
    const TITLE_SNAKE_EXPECTED: &str = "customer_id";
    const VALID_EMAIL: &str = "agent@example.com";
    const INVALID_EMAIL: &str = "not-an-email";
    const KEY_VALUE_TEXT: &str = "alpha=1, beta = two, =skip, gamma=";
    const NUMBER_TEXT: &str = "1234567.89";
    const FORMATTED_NUMBER: &str = "1,234,567.89";
    const NON_NUMBER_TEXT: &str = "not-a-number";
    const SLUG_TEXT: &str = " Hello, Rust!! ";
    const SLUG_EXPECTED: &str = "hello-rust";
    const WHERE_CLAUSE: &str = "amount > 10 AND status != 'ok' OR active = true";
    const WRAPPED_VALUE: &str = "`amount`";
    const WRAPPED_EXPECTED: &str = "amount";

    #[test]
    fn normalizes_sanitizes_and_formats_text() {
        assert_eq!(
            StringUtils::normalize_whitespace(" alpha\t beta\n gamma "),
            "alpha beta gamma"
        );
        assert_eq!(StringUtils::escape_for_csv(CSV_PLAIN_TEXT), CSV_PLAIN_TEXT);
        assert_eq!(
            StringUtils::escape_for_csv(CSV_ESCAPED_TEXT),
            CSV_ESCAPED_EXPECTED
        );
        assert_eq!(
            StringUtils::sanitize_identifier(DIRTY_IDENTIFIER),
            SANITIZED_IDENTIFIER
        );
        assert_eq!(StringUtils::sanitize_identifier("   "), "unnamed");
        assert_eq!(
            StringUtils::truncate_with_ellipsis("alphabet soup", SHORT_TRUNCATE_LIMIT),
            "alpha..."
        );
        assert_eq!(
            StringUtils::truncate_with_ellipsis("alphabet", SHORT_TRUNCATE_LIMIT),
            "alphabet"
        );
        assert_eq!(
            StringUtils::truncate_with_ellipsis("x", ZERO_TRUNCATE_LIMIT),
            "..."
        );
        assert_eq!(
            StringUtils::truncate_with_ellipsis("", ZERO_TRUNCATE_LIMIT),
            ""
        );
        assert_eq!(StringUtils::to_title_case(TITLE_TEXT), TITLE_EXPECTED);
        assert_eq!(
            StringUtils::remove_special_chars(SPECIAL_TEXT),
            SPECIAL_EXPECTED
        );
        assert_eq!(
            StringUtils::clean_column_name(CLEAN_COLUMN),
            CLEAN_COLUMN_EXPECTED
        );
        assert_eq!(
            StringUtils::snake_case_to_title(SNAKE_TEXT),
            SNAKE_TITLE_EXPECTED
        );
        assert_eq!(
            StringUtils::title_to_snake_case(TITLE_SNAKE_TEXT),
            TITLE_SNAKE_EXPECTED
        );
        assert_eq!(StringUtils::to_slug(SLUG_TEXT), SLUG_EXPECTED);
        assert_eq!(
            strip_wrapping_character(WRAPPED_VALUE, BACKTICK_DELIMITER),
            WRAPPED_EXPECTED
        );
    }

    #[test]
    fn parses_delimited_key_value_and_where_clause_text() {
        assert_eq!(
            StringUtils::parse_delimited_values(DELIMITED_TEXT, COMMA_DELIMITER),
            vec!["alpha", "\"beta,gamma\"", "delta"]
        );
        assert!(StringUtils::parse_delimited_values("", COMMA_DELIMITER).is_empty());

        let pairs =
            StringUtils::parse_key_value_pairs(KEY_VALUE_TEXT, COMMA_DELIMITER, EQUALS_DELIMITER);
        assert_eq!(pairs.get("alpha").map(String::as_str), Some("1"));
        assert_eq!(pairs.get("beta").map(String::as_str), Some("two"));
        assert_eq!(pairs.get("gamma").map(String::as_str), Some(""));
        assert!(!pairs.contains_key(""));

        let columns = extract_where_clause_columns(WHERE_CLAUSE);
        assert!(columns.contains("amount"));
        assert!(columns.contains("status"));
        assert!(columns.contains("active"));
        assert!(!columns.contains("10"));
        assert!(!columns.contains("AND"));
        assert!(!columns.contains("true"));
    }

    #[test]
    fn validates_email_and_number_formatting_edges() {
        assert!(StringUtils::is_valid_email_format(VALID_EMAIL));
        assert!(!StringUtils::is_valid_email_format(INVALID_EMAIL));
        assert_eq!(
            StringUtils::format_number_with_separators(NUMBER_TEXT, COMMA_DELIMITER),
            FORMATTED_NUMBER
        );
        assert_eq!(
            StringUtils::format_number_with_separators(NON_NUMBER_TEXT, COMMA_DELIMITER),
            NON_NUMBER_TEXT
        );
    }
}
