//! Uniqueness and functional-dependency contract evaluators.

pub(crate) struct UniqueSpec<'a> {
    pub(crate) contract_id: &'a str,
    pub(crate) table_name: &'a str,
    pub(crate) columns: &'a [String],
}

pub(crate) struct FunctionalDependencySpec<'a> {
    pub(crate) contract_id: &'a str,
    pub(crate) table_name: &'a str,
    pub(crate) determinant_columns: &'a [String],
    pub(crate) dependent_column: &'a str,
}

pub(crate) fn eval_unique(
    tables: &std::collections::BTreeMap<String, crate::RuntimeTable>,
    spec: &UniqueSpec<'_>,
    sink: &mut super::evalbase::ViolationSink,
) {
    debug_assert_ne!(spec.contract_id, "");
    debug_assert_ne!(spec.table_name, "");
    let target = super::evalbase::MissingTarget {
        contract_id: spec.contract_id,
        rule_kind: "unique",
        table_name: spec.table_name,
    };
    let Some(table) = tables.get(spec.table_name) else {
        super::evalbase::push_missing_table(sink, &target);
        return;
    };
    if spec.columns.is_empty() {
        super::evalbase::push_missing_column(sink, &target, "<empty>");
        return;
    }
    for col in spec.columns {
        if table.column(col).is_err() {
            super::evalbase::push_missing_column(sink, &target, col);
            return;
        }
    }
    let row_len = super::evalbase::widen_row_count(table.row_count())
        .min(super::evalbase::MAX_INDEXED_CONTRACT_ROWS);
    let mut first_seen: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    let first_col = spec.columns.first().cloned();
    for (row_idx, row_u64) in (0..row_len).zip(0_u64..) {
        let Some(tuple_key) = super::evalbase::encode_non_null_tuple(table, row_idx, spec.columns)
        else {
            continue;
        };
        if let Some(&prior_row) = first_seen.get(&tuple_key) {
            let detail = format!("{prior_row}:{tuple_key}");
            let digest = super::evalbase::witness_hash(&super::evalbase::WitnessKey {
                contract_id: spec.contract_id,
                table_name: spec.table_name,
                row_index: Some(row_u64),
                detail_key: &detail,
            });
            sink.push(super::rules::ContractViolation {
                contract_id: spec.contract_id.to_string(),
                rule_kind: "unique".to_string(),
                table: spec.table_name.to_string(),
                row_index: Some(row_u64),
                column: first_col.clone(),
                message: format!(
                    "duplicate key tuple in '{}' matching earlier row {prior_row}",
                    spec.table_name
                ),
                witness_digest_b3: digest,
            });
        } else if first_seen.len() < row_len {
            first_seen.insert(tuple_key, row_u64);
        }
    }
}

pub(crate) fn eval_functional_dependency(
    tables: &std::collections::BTreeMap<String, crate::RuntimeTable>,
    spec: &FunctionalDependencySpec<'_>,
    sink: &mut super::evalbase::ViolationSink,
) {
    debug_assert_ne!(spec.contract_id, "");
    debug_assert_ne!(spec.table_name, "");
    let target = super::evalbase::MissingTarget {
        contract_id: spec.contract_id,
        rule_kind: "functional_dependency",
        table_name: spec.table_name,
    };
    let Some(table) = tables.get(spec.table_name) else {
        super::evalbase::push_missing_table(sink, &target);
        return;
    };
    if spec.determinant_columns.is_empty() {
        super::evalbase::push_missing_column(sink, &target, "<empty>");
        return;
    }
    for col in spec.determinant_columns {
        if table.column(col).is_err() {
            super::evalbase::push_missing_column(sink, &target, col);
            return;
        }
    }
    let Ok(dep_col) = table.column(spec.dependent_column) else {
        super::evalbase::push_missing_column(sink, &target, spec.dependent_column);
        return;
    };
    scan_functional_dependency_rows(table, dep_col, spec, sink);
}

fn scan_functional_dependency_rows(
    table: &crate::RuntimeTable,
    dep_col: &crate::RuntimeColumn,
    spec: &FunctionalDependencySpec<'_>,
    sink: &mut super::evalbase::ViolationSink,
) {
    let row_len = super::evalbase::widen_row_count(table.row_count())
        .min(super::evalbase::MAX_INDEXED_CONTRACT_ROWS);
    let mut observed: std::collections::BTreeMap<String, (String, u64)> =
        std::collections::BTreeMap::new();
    for (row_idx, row_u64) in (0..row_len).zip(0_u64..) {
        let Some(det_key) =
            super::evalbase::encode_non_null_tuple(table, row_idx, spec.determinant_columns)
        else {
            continue;
        };
        let dep_val = dep_col
            .values()
            .get(row_idx)
            .map_or_else(|| "N:".to_string(), super::evalbase::encode_scalar);
        match observed.get(&det_key) {
            None => {
                if observed.len() < row_len {
                    observed.insert(det_key, (dep_val, row_u64));
                }
            }
            Some((expected_dep, prior_row)) if expected_dep != &dep_val => {
                let detail = format!("{prior_row}:{det_key}");
                let digest = super::evalbase::witness_hash(&super::evalbase::WitnessKey {
                    contract_id: spec.contract_id,
                    table_name: spec.table_name,
                    row_index: Some(row_u64),
                    detail_key: &detail,
                });
                sink.push(super::rules::ContractViolation {
                    contract_id: spec.contract_id.to_string(),
                    rule_kind: "functional_dependency".to_string(),
                    table: spec.table_name.to_string(),
                    row_index: Some(row_u64),
                    column: Some(spec.dependent_column.to_string()),
                    message: format!(
                        "functional dependency conflict on '{}.{}' against row {prior_row}",
                        spec.table_name, spec.dependent_column
                    ),
                    witness_digest_b3: digest,
                });
            }
            Some(_) => {}
        }
    }
    debug_assert!(observed.len() <= row_len);
    debug_assert_ne!(spec.dependent_column, "");
}
