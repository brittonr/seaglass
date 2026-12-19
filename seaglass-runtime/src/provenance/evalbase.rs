//! Shared violation sink, tuple encoding, and FK/NotNull evaluators.

pub(crate) const MAX_VIOLATIONS_PER_CHECK: usize = 4_096;
pub(crate) const MAX_INDEXED_CONTRACT_ROWS: usize = 10_000_000;
const TUPLE_SEP: char = '\u{1f}';

pub(crate) struct ViolationSink {
    pub(crate) total_count: u64,
    pub(crate) items: Vec<super::rules::ContractViolation>,
}

impl ViolationSink {
    pub(crate) const fn new() -> Self {
        Self {
            total_count: 0,
            items: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, violation: super::rules::ContractViolation) {
        self.total_count = self.total_count.saturating_add(1);
        if self.items.len() < MAX_VIOLATIONS_PER_CHECK {
            self.items.push(violation);
        }
    }
}

pub(crate) struct MissingTarget<'a> {
    pub(crate) contract_id: &'a str,
    pub(crate) rule_kind: &'a str,
    pub(crate) table_name: &'a str,
}

pub(crate) struct WitnessKey<'a> {
    pub(crate) contract_id: &'a str,
    pub(crate) table_name: &'a str,
    pub(crate) row_index: Option<u64>,
    pub(crate) detail_key: &'a str,
}

pub(crate) struct ForeignKeySpec<'a> {
    pub(crate) contract_id: &'a str,
    pub(crate) child_table: &'a str,
    pub(crate) child_column: &'a str,
    pub(crate) parent_table: &'a str,
    pub(crate) parent_column: &'a str,
}

pub(crate) struct NotNullSpec<'a> {
    pub(crate) contract_id: &'a str,
    pub(crate) table_name: &'a str,
    pub(crate) column_name: &'a str,
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::platform_dependent_cast,
        reason = "u32 row counts fit usize on supported 32- and 64-bit targets"
    )
)]
pub(crate) const fn widen_row_count(count: u32) -> usize {
    count as usize
}

pub(crate) fn push_missing_table(sink: &mut ViolationSink, target: &MissingTarget<'_>) {
    debug_assert_ne!(target.contract_id, "");
    debug_assert_ne!(target.table_name, "");
    let digest = witness_hash(&WitnessKey {
        contract_id: target.contract_id,
        table_name: target.table_name,
        row_index: None,
        detail_key: "missing_table",
    });
    sink.push(super::rules::ContractViolation {
        contract_id: target.contract_id.to_string(),
        rule_kind: target.rule_kind.to_string(),
        table: target.table_name.to_string(),
        row_index: None,
        column: None,
        message: format!(
            "required table '{}' was not supplied for contract check",
            target.table_name
        ),
        witness_digest_b3: digest,
    });
}

pub(crate) fn push_missing_column(
    sink: &mut ViolationSink,
    target: &MissingTarget<'_>,
    column_name: &str,
) {
    debug_assert_ne!(target.contract_id, "");
    debug_assert_ne!(column_name, "");
    let digest = witness_hash(&WitnessKey {
        contract_id: target.contract_id,
        table_name: target.table_name,
        row_index: None,
        detail_key: column_name,
    });
    sink.push(super::rules::ContractViolation {
        contract_id: target.contract_id.to_string(),
        rule_kind: target.rule_kind.to_string(),
        table: target.table_name.to_string(),
        row_index: None,
        column: Some(column_name.to_string()),
        message: format!(
            "required column '{}.{column_name}' is missing",
            target.table_name
        ),
        witness_digest_b3: digest,
    });
}

pub(crate) fn encode_non_null_tuple(
    table: &crate::RuntimeTable,
    row_idx: usize,
    columns: &[String],
) -> Option<String> {
    let mut encoded = String::new();
    for (idx, col_name) in columns.iter().enumerate() {
        let value = table.column(col_name).ok()?.values().get(row_idx)?;
        if matches!(value, crate::RuntimeValue::Null) {
            return None;
        }
        if idx > 0 {
            encoded.push(TUPLE_SEP);
        }
        encoded.push_str(&encode_scalar(value));
    }
    Some(encoded)
}

pub(crate) fn encode_scalar(value: &crate::RuntimeValue) -> String {
    match value {
        crate::RuntimeValue::Null => "N:".to_string(),
        crate::RuntimeValue::Boolean(flag) => {
            if *flag {
                "B:1".to_string()
            } else {
                "B:0".to_string()
            }
        }
        crate::RuntimeValue::Integer(num) => format!("I:{num}"),
        crate::RuntimeValue::Float(num) => {
            if num.is_nan() {
                "F:NaN".to_string()
            } else if *num == 0.0 {
                "F:0.0".to_string()
            } else {
                format!("F:{}", num.to_bits())
            }
        }
        crate::RuntimeValue::Text(text) => format!("T:{}:{text}", text.len()),
    }
}

pub(crate) fn witness_hash(key: &WitnessKey<'_>) -> String {
    let row_token = key
        .row_index
        .map_or_else(|| "none".to_string(), |idx| idx.to_string());
    let payload = format!(
        "witness:{}:{}:{row_token}:{}",
        key.contract_id, key.table_name, key.detail_key
    );
    seaglass_registry_model::process_port_blake3_hex(payload.as_bytes())
}

pub(crate) fn eval_foreign_key(
    tables: &std::collections::BTreeMap<String, crate::RuntimeTable>,
    spec: &ForeignKeySpec<'_>,
    sink: &mut ViolationSink,
) {
    debug_assert_ne!(spec.contract_id, "");
    debug_assert_ne!(spec.child_table, "");
    let child_target = MissingTarget {
        contract_id: spec.contract_id,
        rule_kind: "foreign_key",
        table_name: spec.child_table,
    };
    let parent_target = MissingTarget {
        contract_id: spec.contract_id,
        rule_kind: "foreign_key",
        table_name: spec.parent_table,
    };
    let Some(child) = tables.get(spec.child_table) else {
        push_missing_table(sink, &child_target);
        return;
    };
    let Some(parent) = tables.get(spec.parent_table) else {
        push_missing_table(sink, &parent_target);
        return;
    };
    let Ok(child_col) = child.column(spec.child_column) else {
        push_missing_column(sink, &child_target, spec.child_column);
        return;
    };
    let Ok(parent_col) = parent.column(spec.parent_column) else {
        push_missing_column(sink, &parent_target, spec.parent_column);
        return;
    };

    let parent_keys: std::collections::BTreeSet<String> = parent_col
        .values()
        .iter()
        .filter(|val| !matches!(val, crate::RuntimeValue::Null))
        .map(encode_scalar)
        .collect();
    for (val, row_u64) in child_col.values().iter().zip(0_u64..) {
        if matches!(val, crate::RuntimeValue::Null) {
            continue;
        }
        let encoded = encode_scalar(val);
        if !parent_keys.contains(&encoded) {
            let digest = witness_hash(&WitnessKey {
                contract_id: spec.contract_id,
                table_name: spec.child_table,
                row_index: Some(row_u64),
                detail_key: &encoded,
            });
            sink.push(super::rules::ContractViolation {
                contract_id: spec.contract_id.to_string(),
                rule_kind: "foreign_key".to_string(),
                table: spec.child_table.to_string(),
                row_index: Some(row_u64),
                column: Some(spec.child_column.to_string()),
                message: format!(
                    "orphan foreign key reference in '{}.{}' missing from '{}.{}'",
                    spec.child_table, spec.child_column, spec.parent_table, spec.parent_column
                ),
                witness_digest_b3: digest,
            });
        }
    }
}

pub(crate) fn eval_not_null(
    tables: &std::collections::BTreeMap<String, crate::RuntimeTable>,
    spec: &NotNullSpec<'_>,
    sink: &mut ViolationSink,
) {
    debug_assert_ne!(spec.contract_id, "");
    debug_assert_ne!(spec.table_name, "");
    let target = MissingTarget {
        contract_id: spec.contract_id,
        rule_kind: "not_null",
        table_name: spec.table_name,
    };
    let Some(table) = tables.get(spec.table_name) else {
        push_missing_table(sink, &target);
        return;
    };
    let Ok(column) = table.column(spec.column_name) else {
        push_missing_column(sink, &target, spec.column_name);
        return;
    };
    for (value, row_u64) in column.values().iter().zip(0_u64..) {
        let is_blank_text =
            matches!(value, crate::RuntimeValue::Text(text) if text.trim().is_empty());
        if matches!(value, crate::RuntimeValue::Null) || is_blank_text {
            let digest = witness_hash(&WitnessKey {
                contract_id: spec.contract_id,
                table_name: spec.table_name,
                row_index: Some(row_u64),
                detail_key: spec.column_name,
            });
            sink.push(super::rules::ContractViolation {
                contract_id: spec.contract_id.to_string(),
                rule_kind: "not_null".to_string(),
                table: spec.table_name.to_string(),
                row_index: Some(row_u64),
                column: Some(spec.column_name.to_string()),
                message: format!(
                    "null or blank value in required column '{}.{}'",
                    spec.table_name, spec.column_name
                ),
                witness_digest_b3: digest,
            });
        }
    }
}
