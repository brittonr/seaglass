//! Deterministic keyed and keyless row alignment helpers for semantic table diff.

const MAX_INDEXED_ROWS: usize = 10_000_000;

struct PairTables<'a> {
    left: &'a crate::RuntimeTable,
    right: &'a crate::RuntimeTable,
    common_columns: &'a [String],
}

/// Align and compare rows grouped by declared `key_columns` with deterministic FIFO tie-breaking.
pub(crate) fn compare_keyed(
    left: &crate::RuntimeTable,
    right: &crate::RuntimeTable,
    key_columns: &[String],
    common_columns: &[String],
    acc: &mut super::engine::RowAccumulator,
) {
    let tables = PairTables {
        left,
        right,
        common_columns,
    };
    let left_groups = group_rows_by_key(left, key_columns, common_columns);
    let right_groups = group_rows_by_key(right, key_columns, common_columns);
    let all_keys: std::collections::BTreeSet<String> = left_groups
        .keys()
        .chain(right_groups.keys())
        .cloned()
        .collect();
    debug_assert!(all_keys.len() >= left_groups.len());
    debug_assert!(all_keys.len() >= right_groups.len());

    for key in all_keys {
        let left_rows = left_groups.get(&key).map_or(&[][..], Vec::as_slice);
        let right_rows = right_groups.get(&key).map_or(&[][..], Vec::as_slice);
        let paired = left_rows.len().min(right_rows.len());
        for idx in 0..paired {
            let row_hash = super::values::hash_key_occurrence(&key, idx);
            let pair = super::values::OrdinalPair {
                left_row: left_rows[idx],
                right_row: right_rows[idx],
            };
            compare_row_pair(&tables, pair, &row_hash, acc);
        }
        for (offset, &row_idx) in left_rows.iter().skip(paired).enumerate() {
            let row_hash = super::values::hash_key_occurrence(&key, paired.saturating_add(offset));
            record_removed_row(left, row_idx, common_columns, &row_hash, acc);
        }
        for (offset, &row_idx) in right_rows.iter().skip(paired).enumerate() {
            let row_hash = super::values::hash_key_occurrence(&key, paired.saturating_add(offset));
            record_added_row(right, row_idx, common_columns, &row_hash, acc);
        }
    }
}

/// Align and compare rows without declared keys: match value-identical rows FIFO first, then ordinal.
pub(crate) fn compare_keyless(
    left: &crate::RuntimeTable,
    right: &crate::RuntimeTable,
    common_columns: &[String],
    acc: &mut super::engine::RowAccumulator,
) {
    let tables = PairTables {
        left,
        right,
        common_columns,
    };
    let left_len = super::values::widen_u32(left.row_count()).min(MAX_INDEXED_ROWS);
    let right_len = super::values::widen_u32(right.row_count()).min(MAX_INDEXED_ROWS);
    let mut right_by_sig: std::collections::BTreeMap<String, std::collections::VecDeque<usize>> =
        std::collections::BTreeMap::new();
    for r_idx in 0..right_len {
        let sig = super::values::encode_row_signature(right, r_idx, common_columns);
        right_by_sig.entry(sig).or_default().push_back(r_idx);
    }

    let mut unmatched_left = Vec::with_capacity(left_len);
    let mut matched_right = std::collections::BTreeSet::new();
    for l_idx in 0..left_len {
        let sig = super::values::encode_row_signature(left, l_idx, common_columns);
        let matched = right_by_sig
            .get_mut(&sig)
            .and_then(std::collections::VecDeque::pop_front);
        if let Some(r_idx) = matched {
            matched_right.insert(r_idx);
            acc.record_unchanged();
        } else if unmatched_left.len() < left_len {
            unmatched_left.push(l_idx);
        }
    }
    let unmatched_right: Vec<usize> = (0..right_len)
        .filter(|r_idx| !matched_right.contains(r_idx))
        .collect();
    debug_assert_eq!(
        matched_right.len().saturating_add(unmatched_left.len()),
        left_len
    );
    debug_assert_eq!(
        matched_right.len().saturating_add(unmatched_right.len()),
        right_len
    );

    let paired = unmatched_left.len().min(unmatched_right.len());
    for idx in 0..paired {
        let pair = super::values::OrdinalPair {
            left_row: unmatched_left[idx],
            right_row: unmatched_right[idx],
        };
        let row_hash = super::values::hash_ordinal_row(super::values::OrdinalPair {
            left_row: pair.left_row,
            right_row: pair.right_row,
        });
        compare_row_pair(&tables, pair, &row_hash, acc);
    }
    for &l_idx in unmatched_left.iter().skip(paired) {
        let row_hash = super::values::hash_single_ordinal("left", l_idx);
        record_removed_row(left, l_idx, common_columns, &row_hash, acc);
    }
    for &r_idx in unmatched_right.iter().skip(paired) {
        let row_hash = super::values::hash_single_ordinal("right", r_idx);
        record_added_row(right, r_idx, common_columns, &row_hash, acc);
    }
}

fn group_rows_by_key(
    table: &crate::RuntimeTable,
    key_columns: &[String],
    common_columns: &[String],
) -> std::collections::BTreeMap<String, Vec<usize>> {
    let row_len = super::values::widen_u32(table.row_count()).min(MAX_INDEXED_ROWS);
    let mut grouped: std::collections::BTreeMap<String, Vec<(String, usize)>> =
        std::collections::BTreeMap::new();
    for row_idx in 0..row_len {
        let key = super::values::encode_row_signature(table, row_idx, key_columns);
        let sig = super::values::encode_row_signature(table, row_idx, common_columns);
        grouped.entry(key).or_default().push((sig, row_idx));
    }
    grouped
        .into_iter()
        .map(|(key, mut entries)| {
            entries.sort();
            (key, entries.into_iter().map(|(_, idx)| idx).collect())
        })
        .collect()
}

fn compare_row_pair(
    tables: &PairTables<'_>,
    pair: super::values::OrdinalPair,
    row_hash: &str,
    acc: &mut super::engine::RowAccumulator,
) {
    debug_assert_ne!(row_hash, "");
    debug_assert!(pair.left_row < MAX_INDEXED_ROWS);
    let mut is_modified = false;
    for column in tables.common_columns {
        let left_val = super::values::cell_value(tables.left, column, pair.left_row);
        let right_val = super::values::cell_value(tables.right, column, pair.right_row);
        if !super::values::cells_equal(left_val, right_val) {
            is_modified = true;
            acc.record_mutation(super::engine::CellMutation {
                row_key_hash: row_hash,
                column,
                kind: super::types::CellChangeKind::Modified,
                left_val: Some(left_val),
                right_val: Some(right_val),
            });
        }
    }
    if is_modified {
        acc.record_modified();
    } else {
        acc.record_unchanged();
    }
}

fn record_added_row(
    right: &crate::RuntimeTable,
    row_idx: usize,
    common_columns: &[String],
    row_hash: &str,
    acc: &mut super::engine::RowAccumulator,
) {
    acc.record_added();
    for column in common_columns {
        let right_val = super::values::cell_value(right, column, row_idx);
        acc.record_mutation(super::engine::CellMutation {
            row_key_hash: row_hash,
            column,
            kind: super::types::CellChangeKind::Added,
            left_val: None,
            right_val: Some(right_val),
        });
    }
}

fn record_removed_row(
    left: &crate::RuntimeTable,
    row_idx: usize,
    common_columns: &[String],
    row_hash: &str,
    acc: &mut super::engine::RowAccumulator,
) {
    acc.record_removed();
    for column in common_columns {
        let left_val = super::values::cell_value(left, column, row_idx);
        acc.record_mutation(super::engine::CellMutation {
            row_key_hash: row_hash,
            column,
            kind: super::types::CellChangeKind::Removed,
            left_val: Some(left_val),
            right_val: None,
        });
    }
}
