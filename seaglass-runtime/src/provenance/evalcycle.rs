//! Iterative, bounded acyclic-hierarchy contract evaluator.

const MAX_CYCLE_HOPS: usize = 4_096;

pub(crate) struct AcyclicHierarchySpec<'a> {
    pub(crate) contract_id: &'a str,
    pub(crate) table_name: &'a str,
    pub(crate) child_column: &'a str,
    pub(crate) parent_column: &'a str,
}

struct CycleSearchCtx<'a> {
    parent_map: &'a std::collections::BTreeMap<String, (String, u64)>,
    reported_cycles: std::collections::BTreeSet<String>,
    spec: &'a AcyclicHierarchySpec<'a>,
    sink: &'a mut super::evalbase::ViolationSink,
}

struct CycleCandidate<'a> {
    start_node: &'a str,
    cursor: &'a str,
    start_row: u64,
}

pub(crate) fn eval_acyclic_hierarchy(
    tables: &std::collections::BTreeMap<String, crate::RuntimeTable>,
    spec: &AcyclicHierarchySpec<'_>,
    sink: &mut super::evalbase::ViolationSink,
) {
    debug_assert_ne!(spec.contract_id, "");
    debug_assert_ne!(spec.table_name, "");
    let target = super::evalbase::MissingTarget {
        contract_id: spec.contract_id,
        rule_kind: "acyclic_hierarchy",
        table_name: spec.table_name,
    };
    let Some(table) = tables.get(spec.table_name) else {
        super::evalbase::push_missing_table(sink, &target);
        return;
    };
    let Ok(child_col) = table.column(spec.child_column) else {
        super::evalbase::push_missing_column(sink, &target, spec.child_column);
        return;
    };
    let Ok(parent_col) = table.column(spec.parent_column) else {
        super::evalbase::push_missing_column(sink, &target, spec.parent_column);
        return;
    };

    let parent_map = build_parent_map(table.row_count(), child_col, parent_col);
    let mut ctx = CycleSearchCtx {
        parent_map: &parent_map,
        reported_cycles: std::collections::BTreeSet::new(),
        spec,
        sink,
    };
    for (start_node, (_, start_row)) in &parent_map {
        detect_cycle_from_node(start_node, *start_row, &mut ctx);
    }
}

fn build_parent_map(
    row_count: u32,
    child_col: &crate::RuntimeColumn,
    parent_col: &crate::RuntimeColumn,
) -> std::collections::BTreeMap<String, (String, u64)> {
    let row_len =
        super::evalbase::widen_row_count(row_count).min(super::evalbase::MAX_INDEXED_CONTRACT_ROWS);
    let parent_map: std::collections::BTreeMap<String, (String, u64)> = (0..row_len)
        .zip(0_u64..)
        .filter_map(|(row_idx, row_u64)| {
            let c_val = child_col.values().get(row_idx)?;
            let p_val = parent_col.values().get(row_idx)?;
            if matches!(c_val, crate::RuntimeValue::Null)
                || matches!(p_val, crate::RuntimeValue::Null)
            {
                return None;
            }
            Some((
                super::evalbase::encode_scalar(c_val),
                (super::evalbase::encode_scalar(p_val), row_u64),
            ))
        })
        .collect();
    debug_assert!(parent_map.len() <= row_len);
    debug_assert!(row_len <= super::evalbase::MAX_INDEXED_CONTRACT_ROWS);
    parent_map
}

fn detect_cycle_from_node(start_node: &str, start_row: u64, ctx: &mut CycleSearchCtx<'_>) {
    debug_assert_ne!(start_node, "");
    debug_assert!(MAX_CYCLE_HOPS > 0);
    let mut cursor = start_node;
    let mut path_seen = std::collections::BTreeSet::new();
    let mut hops = 0_usize;
    while hops < MAX_CYCLE_HOPS {
        hops = hops.saturating_add(1);
        if !path_seen.insert(cursor.to_string()) {
            let candidate = CycleCandidate {
                start_node,
                cursor,
                start_row,
            };
            record_cycle_if_canonical(&candidate, &path_seen, ctx);
            break;
        }
        let Some((next_parent, _)) = ctx.parent_map.get(cursor) else {
            break;
        };
        cursor = next_parent.as_str();
    }
}

fn record_cycle_if_canonical(
    candidate: &CycleCandidate<'_>,
    path_seen: &std::collections::BTreeSet<String>,
    ctx: &mut CycleSearchCtx<'_>,
) {
    debug_assert_ne!(path_seen.len(), 0);
    debug_assert_ne!(candidate.start_node, "");
    if candidate.cursor != candidate.start_node {
        return;
    }
    let canonical_min = path_seen.iter().next().cloned().unwrap_or_default();
    if !ctx.reported_cycles.insert(canonical_min.clone()) {
        return;
    }
    let digest = super::evalbase::witness_hash(&super::evalbase::WitnessKey {
        contract_id: ctx.spec.contract_id,
        table_name: ctx.spec.table_name,
        row_index: Some(candidate.start_row),
        detail_key: &canonical_min,
    });
    ctx.sink.push(super::rules::ContractViolation {
        contract_id: ctx.spec.contract_id.to_string(),
        rule_kind: "acyclic_hierarchy".to_string(),
        table: ctx.spec.table_name.to_string(),
        row_index: Some(candidate.start_row),
        column: Some(ctx.spec.parent_column.to_string()),
        message: format!(
            "cycle detected in hierarchy '{}' ({} -> {})",
            ctx.spec.table_name, ctx.spec.child_column, ctx.spec.parent_column
        ),
        witness_digest_b3: digest,
    });
}
