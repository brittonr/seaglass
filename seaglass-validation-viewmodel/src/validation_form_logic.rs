//! Functional core: validation form input parsing and construction.
//!
//! Pure functions for validating form inputs, parsing tags, and building
//! `Validation` structs. No framework or I/O dependencies.

use seaglass_types::pipeline::Validation;
use seaglass_types::validation::ValidationMode;

/// Parse a validation mode string into a ValidationMode enum variant.
/// Defaults to Warn for unrecognized values.
pub fn parse_validation_mode(s: &str) -> ValidationMode {
    match s {
        "Strict" => ValidationMode::Strict,
        "Warn" => ValidationMode::Warn,
        "Collect" => ValidationMode::Collect,
        "Skip" => ValidationMode::Skip,
        _ => ValidationMode::Warn,
    }
}

/// Validate that required form fields are non-empty.
/// Returns `Err` with the list of missing field names.
pub fn validate_form_inputs(
    name: &str,
    expression: &str,
    error_message: &str,
) -> Result<(), Vec<&'static str>> {
    let mut missing = Vec::new();
    if name.is_empty() {
        missing.push("name");
    }
    if expression.is_empty() {
        missing.push("expression");
    }
    if error_message.is_empty() {
        missing.push("error_message");
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(missing)
    }
}

/// Parse a comma-separated tags string into a Vec of trimmed, non-empty strings.
pub fn parse_tags(tags_raw: &str) -> Vec<String> {
    tags_raw
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Append a tag to a comma-separated tags string if not already present.
pub fn append_tag(current_tags: &str, new_tag: &str) -> String {
    let tags: Vec<&str> = current_tags
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if tags.contains(&new_tag) {
        current_tags.to_string()
    } else if current_tags.is_empty() {
        new_tag.to_string()
    } else {
        format!("{current_tags}, {new_tag}")
    }
}

/// Build-time input for a `Validation`.
#[derive(Debug, Clone)]
pub struct ValidationDraft<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub expression: &'a str,
    pub error_message: &'a str,
    pub mode: ValidationMode,
    pub color: &'a str,
    pub tags_raw: &'a str,
    pub next_index: u32,
}

/// Build a `Validation` from form input data.
pub fn build_validation(draft: ValidationDraft<'_>) -> Validation {
    let mut validation = Validation::new(draft.name, draft.expression, draft.error_message)
        .with_description(draft.description)
        .with_mode(draft.mode)
        .with_index(draft.next_index);

    if !draft.color.is_empty() {
        validation = validation.with_color(draft.color);
    }

    let tags = parse_tags(draft.tags_raw);
    if !tags.is_empty() {
        validation = validation.with_tags(tags);
    }

    validation
}
