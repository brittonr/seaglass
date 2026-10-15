//! Functional core: pure UI display helpers for templates and formatting.
//!
//! Pure functions for generating SQL templates, formatting search status,
//! and providing UI data. No framework or I/O dependencies. Keyboard shortcut
//! intent lives in `seaglass-command-model`; browser listener effects live in
//! the `seaglass-web` shell.

use crate::numeric_casts::usize_to_u64;
use seaglass_constants::{dimensions, font_size, radius, space};

const RESULT_DISPLAY_OFFSET_COUNT: u64 = 1;
const RGBA_BACKGROUND_ALPHA: &str = "0.15";
const LONG_HEX_CHARS: usize = 6;
const SHORT_HEX_CHARS: usize = 3;
const HEX_COMPONENT_CHARS: usize = 2;
const SECOND_HEX_COMPONENT_START_CHARS: usize = 2;
const THIRD_HEX_COMPONENT_START_CHARS: usize = 4;
const FIRST_SHORT_HEX_END_CHARS: usize = 1;
const SECOND_SHORT_HEX_END_CHARS: usize = 2;
const RGBA_ALPHA_PREFIX_CHARS: usize = 1;
const HEX_RADIX: u32 = 16;
const FALLBACK_ERROR_RGBA_BG: &str = "rgba(239, 68, 68, 0.15)";

/// Inputs for testing a regex pattern against sample text.
pub struct RegexPatternTest<'a> {
    pub pattern: &'a str,
    pub test_text: &'a str,
}

/// Fixed menu position in viewport pixel coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuPosition {
    pub x_px: f64,
    pub y_px: f64,
}

/// Generate a simple CASE template with direct value matching.
/// Pure function: builds SQL template string from column name.
pub fn generate_case_template(column_name: &str) -> String {
    format!(
        "CASE {} \n  WHEN 'value1' THEN 'result1'\n  WHEN 'value2' THEN 'result2'\n  ELSE 'default'\nEND",
        column_name
    )
}

/// Generate a searched CASE template with conditional expressions.
/// Pure function: builds SQL template string from column name.
pub fn generate_searched_case_template(column_name: &str) -> String {
    format!(
        "CASE \n  WHEN {} = 'value1' THEN 'result1'\n  WHEN {} > 10 THEN 'high'\n  ELSE 'low'\nEND",
        column_name, column_name
    )
}

/// Format search status message based on current state.
/// Pure function: returns appropriate status string based on search state.
pub fn format_search_status(current: Option<u64>, total: u64, query: &str) -> String {
    if total > 0 {
        if let Some(current) = current {
            format!(
                "{} of {} results",
                current.saturating_add(RESULT_DISPLAY_OFFSET_COUNT),
                total
            )
        } else {
            format!("{total} results found")
        }
    } else if !query.is_empty() {
        "No matching rows".to_string()
    } else {
        "Enter text to filter rows".to_string()
    }
}

/// Get validation syntax examples as (description, example) tuples.
/// Pure function: returns static example data for UI display.
pub fn validation_syntax_examples() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Column validation", "age >= 0 AND age <= 120"),
        ("Null check", "name IS NOT NULL"),
        (
            "Pattern matching",
            "email MATCHES '^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\\.[a-zA-Z]{2,}$'",
        ),
        ("Multiple conditions", "(age >= 18) AND (status = 'active')"),
        ("Date comparison", "start_date <= '2025-01-01'"),
        ("Range check", "salary BETWEEN 30000 AND 200000"),
        (
            "In list",
            "department IN ('Sales', 'Marketing', 'Engineering')",
        ),
    ]
}

/// Test a regex pattern against text. Returns matched spans or error message.
/// Pure function: no I/O, no side effects.
pub fn test_regex_pattern(input: RegexPatternTest<'_>) -> Option<Result<Vec<(u64, u64)>, String>> {
    if input.pattern.is_empty() {
        return None;
    }
    if input.test_text.is_empty() {
        return None;
    }
    debug_assert!(!input.pattern.is_empty(), "regex pattern must be present");
    debug_assert!(
        !input.test_text.is_empty(),
        "regex sample text must be present"
    );

    match regex::Regex::new(input.pattern) {
        Ok(re) => {
            let matches: Vec<(u64, u64)> = re
                .find_iter(input.test_text)
                .map(|m| {
                    (
                        usize_to_u64(m.start(), "regex match start"),
                        usize_to_u64(m.end(), "regex match end"),
                    )
                })
                .collect();
            Some(Ok(matches))
        }
        Err(e) => Some(Err(e.to_string())),
    }
}

/// Format match count for display. Pure function.
pub fn format_match_count(count: u64) -> String {
    format!(
        "{} match{} found",
        count,
        if count != 1 { "es" } else { "" }
    )
}

/// Apply a WHERE clause template by substituting placeholders with column names and example values.
/// Pure function: no I/O, no side effects.
pub fn apply_where_template(pattern: &str, columns: &[String]) -> String {
    let mut result = pattern.to_string();

    // Replace column placeholders
    if let Some(first_col) = columns.first() {
        result = result.replace("{column}", first_col);
        result = result.replace("{column1}", first_col);
    }
    if let Some(second_col) = columns.get(1) {
        result = result.replace("{column2}", second_col);
    }

    // Replace value placeholders with example defaults
    result = result.replace("{min}", "0");
    result = result.replace("{max}", "100");
    result = result.replace("{value1}", "'example'");
    result = result.replace("{value2}", "'sample'");
    result = result.replace("{value3}", "50");
    result = result.replace("{prefix}", "ABC");
    result = result.replace("{suffix}", "XYZ");
    result = result.replace("{substring}", "test");

    result
}

/// Format a cache status line for the optimization panel.
/// Pure function: no I/O.
pub fn format_cache_status(cache_type: &str, max_size_mb: u32, enabled: bool) -> String {
    if enabled {
        format!("Cache: Active ({cache_type}, {max_size_mb}MB limit)")
    } else {
        "Cache: Disabled".to_string()
    }
}

/// Format an optimization item as (icon, label).
/// Pure function: returns emoji and status text.
pub fn format_optimization_item(label: &str, enabled: bool) -> (&'static str, String) {
    if enabled {
        ("✅", format!("{label}: Active"))
    } else {
        ("⭕", format!("{label}: Disabled"))
    }
}

/// Compute the CSS style for a validation tag with explicit UI policy.
/// Pure function: no I/O, no side effects.
pub fn tag_style(tag: &str, policy: &seaglass_ui_model::ValidationTagColorPolicy) -> String {
    let tag_color = policy
        .get_color(tag)
        .unwrap_or(seaglass_constants::colors::TEXT_MUTED_COLOR);
    format!("background: {tag_color};")
}

/// Compute the CSS style with the published default UI policy.
pub fn tag_style_with_default_policy(tag: &str) -> String {
    let policy = seaglass_ui_model::ValidationTagColorPolicy::with_defaults();
    tag_style(tag, &policy)
}

/// Convert a hex color string to an RGBA string with transparency for background use.
/// Pure function: no I/O, no side effects.
pub fn hex_to_rgba_bg(hex: &str) -> String {
    let trimmed_hex = hex.trim_start_matches('#');
    debug_assert!(
        trimmed_hex.len() <= hex.len(),
        "trimming cannot grow hex input"
    );
    debug_assert!(
        !trimmed_hex.starts_with('#'),
        "hex input should be normalized"
    );
    let hex = trimmed_hex;

    // Handle different hex formats
    if hex.len() == LONG_HEX_CHARS {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[0..HEX_COMPONENT_CHARS], HEX_RADIX),
            u8::from_str_radix(
                &hex[SECOND_HEX_COMPONENT_START_CHARS..THIRD_HEX_COMPONENT_START_CHARS],
                HEX_RADIX,
            ),
            u8::from_str_radix(
                &hex[THIRD_HEX_COMPONENT_START_CHARS..LONG_HEX_CHARS],
                HEX_RADIX,
            ),
        ) {
            return format!("rgba({r}, {g}, {b}, {RGBA_BACKGROUND_ALPHA})");
        }
    } else if hex.len() == SHORT_HEX_CHARS {
        // Short form like #FFF
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(
                &hex[0..FIRST_SHORT_HEX_END_CHARS].repeat(HEX_COMPONENT_CHARS),
                HEX_RADIX,
            ),
            u8::from_str_radix(
                &hex[FIRST_SHORT_HEX_END_CHARS..SECOND_SHORT_HEX_END_CHARS]
                    .repeat(HEX_COMPONENT_CHARS),
                HEX_RADIX,
            ),
            u8::from_str_radix(
                &hex[SECOND_SHORT_HEX_END_CHARS..SHORT_HEX_CHARS].repeat(HEX_COMPONENT_CHARS),
                HEX_RADIX,
            ),
        ) {
            return format!("rgba({r}, {g}, {b}, {RGBA_BACKGROUND_ALPHA})");
        }
    }

    // Handle rgba/rgb format - extract and return with custom opacity
    if hex.starts_with("rgb") {
        // Already in rgb/rgba format, just ensure proper opacity
        if hex.contains("rgba") {
            // Replace existing opacity with 0.15
            if let Some(pos) = hex.rfind(',') {
                return format!(
                    "{}{RGBA_BACKGROUND_ALPHA})",
                    &hex[..pos.saturating_add(RGBA_ALPHA_PREFIX_CHARS)]
                );
            }
        } else if hex.starts_with("rgb(") {
            // Convert rgb to rgba
            let inner = hex.trim_start_matches("rgb(").trim_end_matches(')');
            return format!("rgba({inner}, {RGBA_BACKGROUND_ALPHA})");
        }
        return hex.to_string();
    }

    // Default fallback - error red
    FALLBACK_ERROR_RGBA_BG.to_string()
}

/// Build CSS style string for context menu positioning.
/// Pure function: generates CSS positioning and styling from coordinates.
pub fn build_menu_style(position: MenuPosition) -> String {
    debug_assert!(
        position.x_px.is_finite(),
        "menu x coordinate must be finite"
    );
    debug_assert!(
        position.y_px.is_finite(),
        "menu y coordinate must be finite"
    );

    format!(
        "position: fixed; left: {x}px; top: {y}px; z-index: 1001; \
         background: var(--color-bg-primary); \
         border: var(--border-width) solid var(--color-border-secondary); \
         border-radius: {radius}; \
         box-shadow: 0 2px 10px rgba(0,0,0,0.1); \
         padding: {padding} 0; \
         min-width: {min_width}; \
         font-size: {font_size};",
        radius = radius::MD,
        padding = space::SM,
        min_width = dimensions::CONTEXT_MENU_MIN_WIDTH,
        x = position.x_px,
        y = position.y_px,
        font_size = font_size::MD
    )
}

/// Format a parameter map as key-value lines for display.
/// Pure function: transforms parameter map to formatted display string.
pub fn format_params(params: &std::collections::HashMap<String, String>) -> String {
    if params.is_empty() {
        return "No parameters set".to_string();
    }

    let mut entries: Vec<_> = params.iter().collect();
    entries.sort_unstable_by_key(|(left, _)| *left);
    entries
        .into_iter()
        .map(|(k, v)| format!("{k}: \"{v}\""))
        .collect::<Vec<_>>()
        .join("\n")
}
