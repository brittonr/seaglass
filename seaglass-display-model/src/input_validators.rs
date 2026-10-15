//! Pure input validation functions
//!
//! Functional core: validation logic with no framework dependencies.
//! These are consumed by UI event handlers but contain no side effects.

use crate::numeric_casts::usize_to_u64;

/// Validates that a string is not empty
pub fn required(value: &str) -> Option<String> {
    if value.trim().is_empty() {
        Some("This field is required".to_string())
    } else {
        None
    }
}

/// Validates string length
pub fn length_range(min: u64, max: u64) -> impl Fn(&str) -> Option<String> + Copy {
    move |value: &str| {
        let len = usize_to_u64(value.chars().count(), "input character count");
        if len < min {
            Some(format!("Must be at least {min} characters"))
        } else if len > max {
            Some(format!("Must be no more than {max} characters"))
        } else {
            None
        }
    }
}

/// Validates that a string represents a valid number
pub fn numeric() -> impl Fn(&str) -> Option<String> + Copy {
    |value: &str| {
        if value.trim().is_empty() {
            return None;
        }
        match value.parse::<f64>() {
            Ok(_) => None,
            Err(_) => Some("Must be a valid number".to_string()),
        }
    }
}

/// Validates regex pattern
pub fn regex_pattern() -> impl Fn(&str) -> Option<String> + Copy {
    |value: &str| {
        if value.trim().is_empty() {
            return None;
        }
        match regex::Regex::new(value) {
            Ok(_) => None,
            Err(e) => Some(format!("Invalid regex pattern: {e}")),
        }
    }
}

/// Pure function to apply numeric bounds to a value
/// Extracted from numeric_input_handler for testability
pub fn apply_numeric_bounds<T>(value: T, min: Option<T>, max: Option<T>) -> T
where
    T: PartialOrd + Copy,
{
    match (min, max) {
        (Some(min_val), Some(max_val)) => {
            if value < min_val {
                min_val
            } else if value > max_val {
                max_val
            } else {
                value
            }
        }
        (Some(min_val), None) => {
            if value < min_val {
                min_val
            } else {
                value
            }
        }
        (None, Some(max_val)) => {
            if value > max_val {
                max_val
            } else {
                value
            }
        }
        (None, None) => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_empty_string() {
        assert!(required("").is_some());
    }

    #[test]
    fn required_whitespace_only() {
        assert!(required("   ").is_some());
    }

    #[test]
    fn required_valid_input() {
        assert!(required("hello").is_none());
    }

    #[test]
    fn length_range_too_short() {
        let validator = length_range(3, 10);
        assert!(validator("ab").is_some());
    }

    #[test]
    fn length_range_too_long() {
        let validator = length_range(3, 10);
        assert!(validator("a]".repeat(6).as_str()).is_some());
    }

    #[test]
    fn length_range_exact_min() {
        let validator = length_range(3, 10);
        assert!(validator("abc").is_none());
    }

    #[test]
    fn length_range_exact_max() {
        let validator = length_range(3, 10);
        assert!(validator("abcdefghij").is_none());
    }

    #[test]
    fn length_range_unicode_chars() {
        let validator = length_range(2, 5);
        assert!(validator("日本語").is_none()); // 3 chars
        assert!(validator("日").is_some()); // 1 char < min 2
    }

    #[test]
    fn numeric_valid_integer() {
        assert!(numeric()("42").is_none());
    }

    #[test]
    fn numeric_valid_float() {
        assert!(numeric()("3.14").is_none());
    }

    #[test]
    fn numeric_valid_negative() {
        assert!(numeric()("-5").is_none());
    }

    #[test]
    fn numeric_empty_passes() {
        assert!(numeric()("").is_none());
    }

    #[test]
    fn numeric_whitespace_passes() {
        assert!(numeric()("  ").is_none());
    }

    #[test]
    fn numeric_not_a_number() {
        assert!(numeric()("abc").is_some());
    }

    #[test]
    fn regex_valid_pattern() {
        assert!(regex_pattern()("^[a-z]+$").is_none());
    }

    #[test]
    fn regex_invalid_pattern() {
        assert!(regex_pattern()("[invalid").is_some());
    }

    #[test]
    fn regex_empty_passes() {
        assert!(regex_pattern()("").is_none());
    }

    #[test]
    fn bounds_both_clamps_low() {
        assert_eq!(apply_numeric_bounds(5, Some(10), Some(20)), 10);
    }

    #[test]
    fn bounds_both_clamps_high() {
        assert_eq!(apply_numeric_bounds(25, Some(10), Some(20)), 20);
    }

    #[test]
    fn bounds_both_in_range() {
        assert_eq!(apply_numeric_bounds(15, Some(10), Some(20)), 15);
    }

    #[test]
    fn bounds_min_only() {
        assert_eq!(apply_numeric_bounds(5, Some(10), None), 10);
        assert_eq!(apply_numeric_bounds(15, Some(10), None), 15);
    }

    #[test]
    fn bounds_max_only() {
        assert_eq!(apply_numeric_bounds(25, None, Some(20)), 20);
        assert_eq!(apply_numeric_bounds(15, None, Some(20)), 15);
    }

    #[test]
    fn bounds_none() {
        assert_eq!(apply_numeric_bounds(42, None::<i32>, None), 42);
    }

    #[test]
    fn bounds_with_floats() {
        let result = apply_numeric_bounds(1.5_f64, Some(0.0), Some(1.0));
        assert_eq!(result, 1.0);
    }
}
