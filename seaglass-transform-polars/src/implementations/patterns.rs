//! Functional core: pure regex transformation logic

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// A transformation `pattern` resolved to the regex text to run.
struct ResolvedRegex {
    source: String,
    /// Capture groups the regex defines, not counting group 0 (the whole match).
    capture_groups: usize,
}

fn reject_unknown_params(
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

/// Resolve a transformation's `pattern` parameter to the regex to run.
///
/// A shortcut such as `:email` or `:phone` expands to its predefined regex; any other
/// pattern, including an unknown `:name`, is used as written. The regex is compiled here
/// so parameter validation and execution report an invalid pattern the same way. An empty
/// pattern is refused: it matches between every pair of characters, so `RegexReplace`
/// would insert its replacement throughout the text and `RegexValidate` would pass every
/// value. SQL `MATCHES` does not expand shortcuts: seaglass-sql has no seaglass-types
/// dependency and evaluates `MATCHES` in several places, so adding it needs one shared table.
fn resolve_regex(pattern: &str) -> Result<ResolvedRegex, String> {
    if pattern.is_empty() {
        return Err(
            "must not be empty; an empty pattern matches between every pair of characters"
                .to_string(),
        );
    }
    let source = seaglass_types::regex_utils::expand_pattern(pattern);
    let regex = seaglass_types::regex_cache::compile_regex_pattern(&source)
        .map_err(|error| format!("Invalid regex: {error}"))?;
    // `captures_len` counts the implicit whole-match group, which is never zero.
    let capture_groups = regex.captures_len().saturating_sub(1);
    Ok(ResolvedRegex {
        source,
        capture_groups,
    })
}

/// Resolve a `pattern` parameter to the regex text to run, for callers that do not
/// select a capture group.
fn resolve_regex_pattern(pattern: &str) -> Result<String, String> {
    resolve_regex(pattern).map(|resolved| resolved.source)
}

/// Number of capture groups a `pattern` defines, after `:name` shortcut expansion.
pub fn resolve_capture_group_count(pattern: &str) -> Result<usize, String> {
    resolve_regex(pattern).map(|resolved| resolved.capture_groups)
}

/// Pure: the capture group a `group` parameter selects in a regex that defines
/// `capture_groups` groups besides the whole match.
///
/// An omitted `group` selects group 0, the whole match. A group the pattern does not
/// define can never match, so Polars would yield null for every row; refuse it instead
/// so the mistake is not read as "no row matched".
pub fn select_capture_group(group: Option<&str>, capture_groups: usize) -> Result<usize, String> {
    let Some(text) = group else {
        return Ok(0);
    };
    let index = text
        .parse::<usize>()
        .map_err(|_| "must be a non-negative integer".to_string())?;
    if index <= capture_groups {
        return Ok(index);
    }
    Err(match capture_groups {
        0 => "the pattern has no capture groups, so group must be 0 (the whole match)"
            .to_string(),
        1 => "the pattern has 1 capture group, so group must be 0 (the whole match) or 1"
            .to_string(),
        count => format!(
            "the pattern has {count} capture groups, so group must be from 0 (the whole match) through {count}"
        ),
    })
}

// RegexExtract transformation - extract text matching a pattern
include!("patterns/extract.rs");
include!("patterns/validate.rs");
include!("patterns/replace.rs");

pub fn regex_transformations() -> Vec<(&'static str, crate::registry::BoxedTransformation)> {
    vec![
        ("RegexExtract", Box::new(RegexExtractTransformation)),
        ("RegexValidate", Box::new(RegexValidateTransformation)),
        ("RegexReplace", Box::new(RegexReplaceTransformation)),
    ]
}
