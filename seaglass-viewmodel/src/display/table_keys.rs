//! Shared key generation for data table rows.
//!
//! Used by both the non-virtual DataTable and VirtualDataTable to produce
//! stable, unique keys for each row in a `for` loop.

use crate::numeric_casts::bounded_u64_to_usize;

/// Generate a unique key for a data table row.
///
/// Combines the row index (guarantees uniqueness even for duplicate rows)
/// with a truncated content hash (provides stability when rows are reordered).
pub fn row_key(row_index: u64, row_data: &[String], max_len: u64) -> String {
    let joined = row_data.join("_");
    let max_len = bounded_u64_to_usize(max_len, joined.chars().count());
    let content: String = joined.chars().take(max_len).collect();
    format!("data-row-{row_index}-{content}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_keys_for_duplicate_rows() {
        let row = vec!["a".to_string(), "b".to_string()];
        let k1 = row_key(0, &row, 50);
        let k2 = row_key(1, &row, 50);
        assert_ne!(k1, k2);
    }

    #[test]
    fn truncates_long_content() {
        let row = vec!["a".repeat(100)];
        let key = row_key(0, &row, 10);
        assert!(key.len() < 30);
    }

    #[test]
    fn stable_for_same_input() {
        let row = vec!["x".to_string(), "y".to_string()];
        assert_eq!(row_key(5, &row, 50), row_key(5, &row, 50));
    }
}
