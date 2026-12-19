//! Brush cross-filter matching and promotion to declarative SQL / Nickel Filter nodes.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::types::{
    validate_column_identifier, BrushFilterPromotion, ChartBrushSelection, IdentifierCheck,
};

/// Maximum distinct categories permitted in a single brush selection.
const MAX_BRUSH_CATEGORIES: usize = 64;
/// Maximum length of a single category label in a brush selection.
const MAX_CATEGORY_LEN: usize = 128;

/// Promote a `ChartBrushSelection` into a deterministic SQL predicate and Nickel `Filter` snippet.
pub fn promote_brush_to_filter(
    brush: &ChartBrushSelection,
) -> Result<BrushFilterPromotion, String> {
    validate_column_identifier(IdentifierCheck {
        value: &brush.column,
        field_name: "brush column",
    })?;
    let mut clauses = build_numeric_clauses(brush)?;
    if let Some(cat_clause) = build_category_clause(brush)? {
        clauses.push(cat_clause);
    }
    if clauses.is_empty() {
        return Err(
            "chart brush selection must specify min_value, max_value, or categories".to_string(),
        );
    }
    let predicate_sql = clauses.join(" AND ");
    let escaped_ncl = escape_nickel_string(&predicate_sql);
    let nickel_snippet =
        format!("{{ type = \"Filter\", config = {{ expression = \"{escaped_ncl}\" }} }}");
    debug_assert_ne!(predicate_sql, "");
    debug_assert_ne!(nickel_snippet, "");
    Ok(BrushFilterPromotion {
        column: brush.column.clone(),
        predicate_sql,
        nickel_snippet,
    })
}

/// Evaluate whether a numeric cell matches a `ChartBrushSelection` range.
pub fn matches_brush_numeric(brush: &ChartBrushSelection, value: f64) -> bool {
    if !value.is_finite() {
        return false;
    }
    if let Some(min_v) = brush.min_value {
        if !min_v.is_finite() || value < min_v {
            return false;
        }
    }
    if let Some(max_v) = brush.max_value {
        if !max_v.is_finite() || value > max_v {
            return false;
        }
    }
    debug_assert!(value.is_finite());
    true
}

/// Evaluate whether a string category matches a `ChartBrushSelection` category list.
pub fn matches_brush_category(brush: &ChartBrushSelection, value: &str) -> bool {
    if brush.categories.is_empty() {
        return true;
    }
    let trimmed = value.trim();
    let is_matched = brush.categories.iter().any(|cat| cat.trim() == trimmed);
    debug_assert_ne!(brush.categories.len(), 0);
    is_matched
}

fn build_numeric_clauses(brush: &ChartBrushSelection) -> Result<Vec<String>, String> {
    if brush.min_value.is_some_and(|v| !v.is_finite())
        || brush.max_value.is_some_and(|v| !v.is_finite())
    {
        return Err("brush numeric bounds must be finite".to_string());
    }
    if let (Some(low), Some(high)) = (brush.min_value, brush.max_value) {
        if low > high {
            return Err("brush min_value must be <= max_value".to_string());
        }
    }
    let mut clauses = Vec::new();
    if let Some(low) = brush.min_value {
        clauses.push(format!("{} >= {low}", brush.column));
    }
    if let Some(high) = brush.max_value {
        clauses.push(format!("{} <= {high}", brush.column));
    }
    Ok(clauses)
}

fn build_category_clause(brush: &ChartBrushSelection) -> Result<Option<String>, String> {
    if brush.categories.is_empty() {
        return Ok(None);
    }
    if brush.categories.len() > MAX_BRUSH_CATEGORIES {
        return Err(format!(
            "brush categories cannot exceed {MAX_BRUSH_CATEGORIES} values"
        ));
    }
    let mut unique: BTreeSet<String> = BTreeSet::new();
    for raw in &brush.categories {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.len() > MAX_CATEGORY_LEN
            || trimmed.chars().any(char::is_control)
        {
            return Err("brush category values must be non-empty printable strings".to_string());
        }
        unique.insert(trimmed.to_string());
    }
    let quoted: Vec<String> = unique
        .into_iter()
        .map(|cat| format!("'{}'", escape_sql_single_quoted(&cat)))
        .collect();
    let clause = if quoted.len() == 1 {
        format!("{} = {}", brush.column, quoted[0])
    } else {
        format!("{} IN ({})", brush.column, quoted.join(", "))
    };
    Ok(Some(clause))
}

fn escape_sql_single_quoted(value: &str) -> String {
    value.replace('\'', "''")
}

fn escape_nickel_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}
