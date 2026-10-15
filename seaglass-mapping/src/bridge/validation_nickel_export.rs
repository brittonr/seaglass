//! Functional core: pure Nickel export logic for validation rules.
//!
//! Produces Nickel source using stdlib mapping helpers (V.mapping_not_null,
//! V.mapping_regex, etc.) for readable, composable output files.
//!
//! The mapping helpers produce ValidationRule records for the MappingDocument
//! schema. Pipeline validation uses V.not_null, V.matches, etc. instead.

use seaglass_types::pipeline::validation_item::Validation;

#[derive(Clone, Copy)]
struct ValidationPattern<'a> {
    column: &'a str,
    expression: &'a str,
    message: &'a str,
}

#[derive(Clone, Copy)]
struct BetweenPattern<'a> {
    column: &'a str,
    expr_lower: &'a str,
}

/// Generate Nickel source for validation rules using stdlib helpers.
///
/// Functional core: pure conversion, no I/O.
pub fn generate_validation_nickel(validations: &[Validation]) -> String {
    let stdlib = seaglass_config_nickel::stdlib::VALIDATIONS;

    if validations.is_empty() {
        return format!("let V = {stdlib} in\n[]");
    }

    let calls: Vec<String> = validations
        .iter()
        .filter(|v| v.enabled)
        .map(|v| format!("  {},", validation_to_nickel_call(v)))
        .collect();

    let calls_str = calls.join("\n");
    format!("let V = {stdlib} in\n[\n{calls_str}\n]")
}

/// Convert a single Validation to a Nickel stdlib call string.
///
/// Infers the validation type from the expression content and available fields.
/// Falls back to a plain Nickel record for unrecognizable patterns.
fn validation_to_nickel_call(validation: &Validation) -> String {
    debug_assert!(!validation.name.contains('\0'));
    debug_assert!(!validation.error_message.contains('\0'));

    let column = validation.column.as_deref().unwrap_or("");
    let expression = validation.expression.as_deref().unwrap_or("");
    let message = &validation.error_message;
    let pattern = ValidationPattern {
        column,
        expression,
        message,
    };

    // Try to match known validation patterns.
    if let Some(call) = try_not_null_pattern(pattern) {
        return call;
    }
    if let Some(call) = try_regex_pattern(pattern) {
        return call;
    }
    if let Some(call) = try_range_pattern(pattern) {
        return call;
    }

    // Fallback: use V.custom if we have both column and expression.
    if !column.is_empty() && !expression.is_empty() {
        return format!(
            "V.mapping_custom \"{}\" \"{}\" \"{}\"",
            escape_ncl_string(column),
            escape_ncl_string(expression),
            escape_ncl_string(message)
        );
    }

    // Last resort: plain Nickel record.
    let mut fields = vec![
        format!("name = \"{}\"", escape_ncl_string(&validation.name)),
        format!("error_message = \"{}\"", escape_ncl_string(message)),
    ];
    if !column.is_empty() {
        fields.push(format!("column = \"{}\"", escape_ncl_string(column)));
    }
    if !expression.is_empty() {
        fields.push(format!(
            "expression = \"{}\"",
            escape_ncl_string(expression)
        ));
    }
    fields.push(format!("index = {}", validation.index));
    format!("{{ {} }}", fields.join(", "))
}

/// Detect "not null" style validations.
///
/// Matches expressions like: "column IS NOT NULL", "column != null", or
/// validations with name containing "not_null" / "required".
fn try_not_null_pattern(input: ValidationPattern<'_>) -> Option<String> {
    debug_assert!(!input.expression.contains('\0'));
    debug_assert!(!input.message.contains('\0'));

    if input.column.is_empty() {
        return None;
    }

    let expr_lower = input.expression.to_lowercase();
    let is_presence_check = expr_lower.contains("is not null")
        || expr_lower.contains("!= null")
        || expr_lower.contains("is_not_null")
        || expr_lower.contains("not_null")
        || (expr_lower.contains("not") && expr_lower.contains("null"));

    if is_presence_check {
        Some(format!(
            "V.mapping_not_null \"{}\" \"{}\"",
            escape_ncl_string(input.column),
            escape_ncl_string(input.message)
        ))
    } else {
        None
    }
}

/// Detect regex validation patterns.
///
/// Matches expressions containing regex metacharacters (^, $, *, +, [, etc.)
/// or expressions starting with "MATCHES" / "LIKE".
fn try_regex_pattern(input: ValidationPattern<'_>) -> Option<String> {
    debug_assert!(!input.expression.contains('\0'));
    debug_assert!(!input.message.contains('\0'));

    if input.column.is_empty() || input.expression.is_empty() {
        return None;
    }

    let expr_lower = input.expression.to_lowercase();
    let has_regex_markers = input.expression.contains('^')
        || input.expression.contains('$')
        || input.expression.contains('[')
        || input.expression.contains("\\w")
        || input.expression.contains("\\d")
        || expr_lower.starts_with("matches")
        || expr_lower.starts_with("regex");

    if has_regex_markers {
        // Extract the pattern — if expression starts with MATCHES/REGEX, strip the prefix.
        let pattern = if expr_lower.starts_with("matches ") {
            &input.expression[8..]
        } else if expr_lower.starts_with("regex ") {
            &input.expression[6..]
        } else {
            input.expression
        }
        .trim()
        .trim_matches('"')
        .trim_matches('\'');

        Some(format!(
            "V.mapping_regex \"{}\" \"{}\" \"{}\"",
            escape_ncl_string(input.column),
            escape_ncl_string(pattern),
            escape_ncl_string(input.message)
        ))
    } else {
        None
    }
}

/// Detect range validation patterns.
///
/// Matches expressions like "column BETWEEN 0 AND 150", "column >= 0 AND column <= 150",
/// or "0..150" range notation.
fn try_range_pattern(input: ValidationPattern<'_>) -> Option<String> {
    debug_assert!(!input.expression.contains('\0'));
    debug_assert!(!input.message.contains('\0'));

    if input.column.is_empty() || input.expression.is_empty() {
        return None;
    }

    // Try "min..max" notation.
    if let Some((min, max)) = parse_dot_range(input.expression) {
        return Some(format!(
            "V.mapping_range \"{}\" {} {} \"{}\"",
            escape_ncl_string(input.column),
            min,
            max,
            escape_ncl_string(input.message)
        ));
    }

    // Try "BETWEEN min AND max" notation.
    let expr_lower = input.expression.to_lowercase();
    if let Some(between_match) = parse_between(BetweenPattern {
        column: input.column,
        expr_lower: &expr_lower,
    }) {
        return Some(format!(
            "V.mapping_range \"{}\" {} {} \"{}\"",
            escape_ncl_string(input.column),
            between_match.0,
            between_match.1,
            escape_ncl_string(input.message)
        ));
    }

    None
}

/// Parse "min..max" range notation.
fn parse_dot_range(expression: &str) -> Option<(f64, f64)> {
    let parts: Vec<&str> = expression.split("..").collect();
    if parts.len() != 2 {
        return None;
    }
    let min: f64 = parts[0].trim().parse().ok()?;
    let max: f64 = parts[1].trim().parse().ok()?;
    Some((min, max))
}

/// Parse "column BETWEEN min AND max" notation.
fn parse_between(input: BetweenPattern<'_>) -> Option<(f64, f64)> {
    debug_assert!(!input.column.is_empty());
    debug_assert!(!input.expr_lower.is_empty());

    let col_lower = input.column.to_lowercase();
    let pattern = format!("{col_lower} between ");
    if !input.expr_lower.starts_with(&pattern) {
        return None;
    }
    let rest = &input.expr_lower[pattern.len()..];
    let parts: Vec<&str> = rest.split(" and ").collect();
    if parts.len() != 2 {
        return None;
    }
    let min: f64 = parts[0].trim().parse().ok()?;
    let max: f64 = parts[1].trim().parse().ok()?;
    Some((min, max))
}

/// Escape a string for use inside Nickel double-quoted strings.
fn escape_ncl_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
