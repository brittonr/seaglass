//! CASE expression manipulation utilities.
//!
//! # FCIS: Functional Core
//!
//! All functions in this module are pure transformations that manipulate
//! CASE expression strings. They have no I/O, no side effects, and work
//! purely on string inputs.

/// Insert a WHEN clause before END in a CASE expression.
/// Returns None if the expression doesn't contain both CASE and END.
pub fn insert_when_clause(expr: &str) -> Option<String> {
    if !expr.contains("CASE") || !expr.contains("END") {
        return None;
    }
    let parts: Vec<&str> = expr.rsplitn(2, "END").collect();
    if parts.len() == 2 {
        Some(format!(
            "{}  WHEN 'value' THEN 'result'\nEND{}",
            parts[1], parts[0]
        ))
    } else {
        None
    }
}

/// Insert an ELSE clause before END in a CASE expression.
/// Returns None if the expression doesn't contain CASE and END, or already has ELSE.
pub fn insert_else_clause(expr: &str) -> Option<String> {
    if !expr.contains("CASE") || !expr.contains("END") || expr.contains("ELSE") {
        return None;
    }
    let parts: Vec<&str> = expr.rsplitn(2, "END").collect();
    if parts.len() == 2 {
        Some(format!("{}  ELSE 'default'\nEND{}", parts[1], parts[0]))
    } else {
        None
    }
}
