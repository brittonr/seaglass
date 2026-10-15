//! Pure execution memory-budget policy helpers.
//!
//! Functional core: converts explicit execution options into byte limits without
//! reading files, clocks, caches, or pipeline state. The orchestrator shell uses
//! the resulting facts when initializing runtime state.

use super::{ExecutionOptions, ExecutorError, DEFAULT_MEMORY_BUDGET_MB};

const BYTES_PER_MEBIBYTE: u64 = 1_048_576_u64;

/// Convert memory-budget execution options into an optional byte limit.
pub fn configured_memory_budget_bytes(
    options: &ExecutionOptions,
) -> Result<Option<u64>, ExecutorError> {
    let Some(budget_mb) = memory_budget_mb_or_default(options) else {
        return Ok(None);
    };

    let budget_mb_u64 = u64::try_from(budget_mb).map_err(|_| budget_overflow_error(budget_mb))?;
    let budget_bytes = budget_mb_u64
        .checked_mul(BYTES_PER_MEBIBYTE)
        .ok_or_else(|| budget_overflow_error(budget_mb))?;
    Ok(Some(budget_bytes))
}

fn memory_budget_mb_or_default(options: &ExecutionOptions) -> Option<usize> {
    if !options.enable_memory_budget {
        return None;
    }

    match options.memory_budget_mb {
        Some(budget_mb) => Some(budget_mb),
        None => Some(DEFAULT_MEMORY_BUDGET_MB),
    }
}

fn budget_overflow_error(budget_mb: usize) -> ExecutorError {
    ExecutorError::Configuration(format!(
        "Memory budget {budget_mb}MB cannot be represented as bytes"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_budget_enabled_without_value_uses_default_budget() {
        let mut options = ExecutionOptions::default();
        options.enable_memory_budget = true;
        options.memory_budget_mb = None;

        let bytes = configured_memory_budget_bytes(&options)
            .expect("default budget should convert")
            .expect("enabled budget should produce byte limit");

        assert_eq!(
            bytes,
            u64::try_from(DEFAULT_MEMORY_BUDGET_MB)
                .expect("default budget should fit u64")
                .checked_mul(BYTES_PER_MEBIBYTE)
                .expect("default budget bytes should fit u64")
        );
    }

    #[test]
    fn memory_budget_disabled_ignores_missing_value() {
        let mut options = ExecutionOptions::default();
        options.enable_memory_budget = false;
        options.memory_budget_mb = None;

        let bytes =
            configured_memory_budget_bytes(&options).expect("disabled budget should not error");

        assert!(bytes.is_none());
    }

    #[test]
    fn memory_budget_rejects_unrepresentable_byte_limit() {
        let mut options = ExecutionOptions::default();
        options.enable_memory_budget = true;
        options.memory_budget_mb = Some(usize::MAX);

        let error = configured_memory_budget_bytes(&options)
            .expect_err("unrepresentable budget should fail before runtime state");

        assert!(error.to_string().contains("cannot be represented as bytes"));
    }
}
