//! Deterministic semantic comparison core over backend-neutral `RuntimeTable`s.

const INITIAL_SAMPLE_CAPACITY: usize = 64;

struct SchemaSummary {
    added_columns: Vec<String>,
    removed_columns: Vec<String>,
    type_changes: Vec<super::types::ColumnTypeChange>,
    common_columns: Vec<String>,
}

pub(crate) struct CellMutation<'a> {
    pub(crate) row_key_hash: &'a str,
    pub(crate) column: &'a str,
    pub(crate) kind: super::types::CellChangeKind,
    pub(crate) left_val: Option<&'a crate::RuntimeValue>,
    pub(crate) right_val: Option<&'a crate::RuntimeValue>,
}

pub(crate) struct RowAccumulator {
    added_rows: u64,
    removed_rows: u64,
    modified_rows: u64,
    unchanged_rows: u64,
    column_mutation_counts: std::collections::BTreeMap<String, u64>,
    sample_changes: Vec<super::types::TableDiffCellChange>,
    max_sample_count: usize,
    redact_values: bool,
}

impl RowAccumulator {
    fn new(max_sample_count: usize, redact_values: bool) -> Self {
        Self {
            added_rows: 0,
            removed_rows: 0,
            modified_rows: 0,
            unchanged_rows: 0,
            column_mutation_counts: std::collections::BTreeMap::new(),
            sample_changes: Vec::with_capacity(max_sample_count.min(INITIAL_SAMPLE_CAPACITY)),
            max_sample_count,
            redact_values,
        }
    }

    pub(crate) const fn record_added(&mut self) {
        self.added_rows = self.added_rows.saturating_add(1);
    }

    pub(crate) const fn record_removed(&mut self) {
        self.removed_rows = self.removed_rows.saturating_add(1);
    }

    pub(crate) const fn record_modified(&mut self) {
        self.modified_rows = self.modified_rows.saturating_add(1);
    }

    pub(crate) const fn record_unchanged(&mut self) {
        self.unchanged_rows = self.unchanged_rows.saturating_add(1);
    }

    pub(crate) fn record_mutation(&mut self, mutation: CellMutation<'_>) {
        debug_assert_ne!(mutation.row_key_hash, "");
        debug_assert_ne!(mutation.column, "");
        let entry = self
            .column_mutation_counts
            .entry(mutation.column.to_string())
            .or_insert(0);
        *entry = entry.saturating_add(1);
        if self.sample_changes.len() < self.max_sample_count {
            let left_preview = if self.redact_values {
                None
            } else {
                mutation.left_val.map(super::values::format_preview)
            };
            let right_preview = if self.redact_values {
                None
            } else {
                mutation.right_val.map(super::values::format_preview)
            };
            self.sample_changes.push(super::types::TableDiffCellChange {
                row_key_hash: mutation.row_key_hash.to_string(),
                column: mutation.column.to_string(),
                change_kind: mutation.kind,
                left_preview,
                right_preview,
            });
        }
    }
}

/// Compare two `RuntimeTable` instances deterministically and seal a BLAKE3 diff report.
pub(crate) fn execute_table_comparison(
    left: &crate::RuntimeTable,
    right: &crate::RuntimeTable,
    options: &super::types::TableDiffOptions,
) -> Result<super::types::TableDiffReport, super::types::TableDiffError> {
    validate_key_columns(left, right, &options.key_columns)?;
    let schema = compute_schema_summary(left, right);
    let mut acc = RowAccumulator::new(options.bounded_sample_count(), options.redact_values);

    if options.key_columns.is_empty() {
        super::align::compare_keyless(left, right, &schema.common_columns, &mut acc);
    } else {
        super::align::compare_keyed(
            left,
            right,
            &options.key_columns,
            &schema.common_columns,
            &mut acc,
        );
    }

    let left_rows = u64::from(left.row_count());
    let right_rows = u64::from(right.row_count());
    debug_assert_eq!(
        acc.unchanged_rows
            .saturating_add(acc.modified_rows)
            .saturating_add(acc.removed_rows),
        left_rows
    );
    debug_assert_eq!(
        acc.unchanged_rows
            .saturating_add(acc.modified_rows)
            .saturating_add(acc.added_rows),
        right_rows
    );

    let mut report = super::types::TableDiffReport {
        schema_version: super::types::TABLE_DIFF_SCHEMA_VERSION.to_string(),
        key_columns: options.key_columns.clone(),
        redact_values: options.redact_values,
        added_columns: schema.added_columns,
        removed_columns: schema.removed_columns,
        type_changes: schema.type_changes,
        left_rows,
        right_rows,
        added_rows: acc.added_rows,
        removed_rows: acc.removed_rows,
        modified_rows: acc.modified_rows,
        unchanged_rows: acc.unchanged_rows,
        column_mutation_counts: acc.column_mutation_counts,
        sample_changes: acc.sample_changes,
        receipt_digest_b3: String::new(),
    };
    report.receipt_digest_b3 = super::receipt::compute_digest(&report);
    Ok(report)
}

fn validate_key_columns(
    left: &crate::RuntimeTable,
    right: &crate::RuntimeTable,
    key_columns: &[String],
) -> Result<(), super::types::TableDiffError> {
    let mut seen = std::collections::BTreeSet::new();
    for key in key_columns {
        if key.trim().is_empty() {
            return Err(super::types::TableDiffError::InvalidKeyColumn {
                column: key.clone(),
                reason: "key column name cannot be empty".to_string(),
            });
        }
        if !seen.insert(key.as_str()) {
            return Err(super::types::TableDiffError::InvalidKeyColumn {
                column: key.clone(),
                reason: "key column name is duplicated".to_string(),
            });
        }
        if left.column(key).is_err() {
            return Err(super::types::TableDiffError::MissingKeyColumn {
                side: super::io::left_side_label(),
                column: key.clone(),
            });
        }
        if right.column(key).is_err() {
            return Err(super::types::TableDiffError::MissingKeyColumn {
                side: super::io::right_side_label(),
                column: key.clone(),
            });
        }
    }
    debug_assert_eq!(seen.len(), key_columns.len());
    debug_assert!(key_columns.iter().all(|k| left.column(k).is_ok()));
    Ok(())
}

fn compute_schema_summary(
    left: &crate::RuntimeTable,
    right: &crate::RuntimeTable,
) -> SchemaSummary {
    let left_types: std::collections::BTreeMap<String, crate::RuntimeDataType> = left
        .columns()
        .iter()
        .map(|col| (col.name().to_string(), col.data_type()))
        .collect();
    let right_types: std::collections::BTreeMap<String, crate::RuntimeDataType> = right
        .columns()
        .iter()
        .map(|col| (col.name().to_string(), col.data_type()))
        .collect();

    let removed_columns: Vec<String> = left_types
        .keys()
        .filter(|name| !right_types.contains_key(*name))
        .cloned()
        .collect();
    let added_columns: Vec<String> = right_types
        .keys()
        .filter(|name| !left_types.contains_key(*name))
        .cloned()
        .collect();
    let common_columns: Vec<String> = left_types
        .keys()
        .filter(|name| right_types.contains_key(*name))
        .cloned()
        .collect();
    let type_changes: Vec<super::types::ColumnTypeChange> = left_types
        .iter()
        .filter_map(|(name, left_dt)| {
            let right_dt = right_types.get(name)?;
            if left_dt == right_dt {
                None
            } else {
                Some(super::types::ColumnTypeChange {
                    column: name.clone(),
                    left_type: super::values::format_data_type(*left_dt).to_string(),
                    right_type: super::values::format_data_type(*right_dt).to_string(),
                })
            }
        })
        .collect();
    debug_assert!(common_columns.len() <= left_types.len());
    debug_assert!(added_columns.len() <= right_types.len());
    SchemaSummary {
        added_columns,
        removed_columns,
        type_changes,
        common_columns,
    }
}
