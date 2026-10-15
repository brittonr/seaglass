//! Shared pure comparison semantics for SQL oracle and mutation rails.
//!
//! This module has no effects. Integration-test shells execute queries and
//! pass normalized rows here for deterministic multiset/tolerance comparison.

const NUMERIC_ABS_TOLERANCE: f64 = 0.000_000_001;
const NUMERIC_REL_TOLERANCE: f64 = 0.000_000_001;

/// Compare normalized result rows as an order-insensitive multiset.
#[must_use]
pub fn row_multisets_match(left: &[Vec<String>], right: &[Vec<String>]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut left_sorted = left.to_vec();
    let mut right_sorted = right.to_vec();
    left_sorted.sort();
    right_sorted.sort();
    left_sorted
        .iter()
        .zip(right_sorted.iter())
        .all(|(left_row, right_row)| rows_match(left_row, right_row))
}

/// Compare normalized single-string rows as an order-insensitive multiset.
#[must_use]
pub fn line_multisets_match(left: &[String], right: &[String]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut left_sorted = left.to_vec();
    let mut right_sorted = right.to_vec();
    left_sorted.sort();
    right_sorted.sort();
    left_sorted == right_sorted
}

fn rows_match(left: &[String], right: &[String]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right.iter())
        .all(|(left_cell, right_cell)| cells_match(left_cell, right_cell))
}

/// Compare normalized cells exactly, except numeric cells use the shared
/// narrow absolute/relative tolerance.
#[must_use]
pub fn cells_match(left: &str, right: &str) -> bool {
    match (left.parse::<f64>(), right.parse::<f64>()) {
        (Ok(left_number), Ok(right_number)) => {
            let magnitude = left_number.abs().max(right_number.abs());
            let tolerance = NUMERIC_ABS_TOLERANCE.max(NUMERIC_REL_TOLERANCE * magnitude);
            (left_number - right_number).abs() <= tolerance
        }
        _ => left == right,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_tolerance_accepts_close_and_rejects_far_values() {
        assert!(cells_match("1.0000000001", "1.0000000002"));
        // High magnitude distinguishes relative-tolerance multiplication from
        // an invalid division mutation: 0.0005 is within 1e-9 * 1,000,000.
        assert!(cells_match("1000000", "1000000.0005"));
        assert!(!cells_match("1.0", "1.1"));
        assert!(!cells_match("text", "other"));
    }

    #[test]
    fn row_multiset_preserves_duplicates_and_ignores_order() {
        let first = vec!["1".to_string(), "a".to_string()];
        let second = vec!["2".to_string(), "b".to_string()];
        assert!(row_multisets_match(
            &[first.clone(), second.clone()],
            &[second.clone(), first.clone()]
        ));
        assert!(!row_multisets_match(
            std::slice::from_ref(&first),
            &[first.clone(), first.clone()]
        ));
    }

    #[test]
    fn line_multiset_preserves_cardinality_and_ignores_order() {
        assert!(line_multisets_match(
            &["a".to_string(), "b".to_string()],
            &["b".to_string(), "a".to_string()]
        ));
        assert!(!line_multisets_match(
            &["a".to_string()],
            &["a".to_string(), "a".to_string()]
        ));
    }
}
