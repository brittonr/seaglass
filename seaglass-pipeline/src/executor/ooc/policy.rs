//! Deterministic pure planner for out-of-core chunked execution.
//!
//! Functional core: performs no filesystem reads, clock reads, or randomness.

type ExecError = crate::executor::ExecutorError;
type BudgetPlan = super::types::OutOfCorePlan;
type BudgetRequest<'a> = super::types::OutOfCorePlanRequest<'a>;
type MemoryBudget = super::types::StreamingMemoryBudget;

/// Operators that require full-dataset materialization even when unrecognized by the registry.
const EXTRA_EAGER_OPERATORS: &[&str] = &[
    "aggregate",
    "deduplicate",
    "groupby",
    "group_by",
    "join",
    "pivot",
    "rank",
    "sort",
    "sqlquery",
    "sql_query",
    "unpivot",
    "window",
];

/// Plan deterministic chunked execution under an explicit memory budget.
///
/// Never drops streaming silently: whenever `out_of_core_active` is `false`,
/// `fallback_reason` is guaranteed to be `Some(...)`.
pub fn plan_out_of_core_execution(request: &BudgetRequest<'_>) -> Result<BudgetPlan, ExecError> {
    super::types::validate_budget(request.budget)?;

    let effective_chunk_rows =
        compute_effective_chunk_rows(request.budget, request.estimated_row_bytes);

    if let Some(eager_op) = first_eager_only_operator(request.operator_names) {
        let spill_note = if request.budget.spill_enabled {
            "spill enabled for fallback staging"
        } else {
            "spill disabled"
        };
        let reason = format!(
            "eager-only operator '{eager_op}' requires full dataset materialization ({spill_note})"
        );
        debug_assert_ne!(reason.len(), 0);
        return Ok(BudgetPlan {
            out_of_core_active: false,
            estimated_chunks: 1,
            max_chunk_rows: effective_chunk_rows,
            fallback_reason: Some(reason),
        });
    }

    if let Some(row_bytes) = request.estimated_row_bytes {
        if row_bytes > request.budget.max_memory_bytes && !request.budget.spill_enabled {
            let reason = format!(
                "estimated row size ({row_bytes} bytes) exceeds max_memory_bytes ({}) with spill disabled",
                request.budget.max_memory_bytes
            );
            debug_assert_ne!(reason.len(), 0);
            return Ok(BudgetPlan {
                out_of_core_active: false,
                estimated_chunks: 1,
                max_chunk_rows: effective_chunk_rows,
                fallback_reason: Some(reason),
            });
        }
    }

    let estimated_chunks =
        estimate_chunk_count(request.estimated_total_rows, effective_chunk_rows)?;
    debug_assert_ne!(effective_chunk_rows, 0);

    Ok(BudgetPlan {
        out_of_core_active: true,
        estimated_chunks,
        max_chunk_rows: effective_chunk_rows,
        fallback_reason: None,
    })
}

/// Return the first operator name that requires full-dataset materialization.
pub fn first_eager_only_operator<'a>(operator_names: &'a [&'a str]) -> Option<&'a str> {
    for &operator_name in operator_names {
        let trimmed = operator_name.trim();
        if trimmed.is_empty() {
            continue;
        }
        if is_extra_eager_operator(trimmed) {
            return Some(trimmed);
        }
        if !crate::streaming::transformations::StreamingTransformationExecutor::is_streaming_compatible(
            trimmed,
        ) {
            return Some(trimmed);
        }
    }
    None
}

fn is_extra_eager_operator(operator_name: &str) -> bool {
    debug_assert_ne!(operator_name.len(), 0);
    for &candidate in EXTRA_EAGER_OPERATORS {
        if candidate.eq_ignore_ascii_case(operator_name) {
            return true;
        }
    }
    false
}

pub(super) fn compute_effective_chunk_rows(
    budget: &MemoryBudget,
    estimated_row_bytes: Option<u64>,
) -> usize {
    debug_assert_ne!(budget.target_chunk_rows, 0);
    debug_assert_ne!(budget.max_memory_bytes, 0);

    let Some(row_bytes) = estimated_row_bytes else {
        return budget.target_chunk_rows;
    };
    let Some(rows_for_memory) = budget.max_memory_bytes.checked_div(row_bytes) else {
        return budget.target_chunk_rows;
    };
    let bounded_rows = match usize::try_from(rows_for_memory) {
        Ok(converted) => converted,
        Err(_) => usize::MAX,
    };
    budget.target_chunk_rows.min(bounded_rows).max(1)
}

fn estimate_chunk_count(
    estimated_total_rows: Option<u64>,
    max_chunk_rows: usize,
) -> Result<u64, ExecError> {
    debug_assert_ne!(max_chunk_rows, 0);
    let Some(total_rows) = estimated_total_rows else {
        return Ok(1);
    };
    if total_rows == 0 {
        return Ok(0);
    }
    let chunk_rows_u64 = super::types::usize_to_u64(max_chunk_rows, "max_chunk_rows")?;
    let Some(quotient) = total_rows.checked_div(chunk_rows_u64) else {
        return Err(ExecError::Configuration(
            "out-of-core max_chunk_rows must be positive".to_string(),
        ));
    };
    let Some(remainder) = total_rows.checked_rem(chunk_rows_u64) else {
        return Err(ExecError::Configuration(
            "out-of-core max_chunk_rows must be positive".to_string(),
        ));
    };
    if remainder == 0 {
        return Ok(quotient);
    }
    quotient.checked_add(1).ok_or_else(|| {
        ExecError::Configuration("out-of-core estimated_chunks overflowed u64".to_string())
    })
}
