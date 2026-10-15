//! Validation-owned tabular backend port.
//!
//! The trait is the functional-core boundary for validation semantics that only need
//! table facts. Concrete dataframe engines install adapters from sibling modules.

const ZERO_ROWS: u64 = 0;

/// Backend-neutral facts needed to compute a null-rate decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NullRateFacts {
    pub(crate) null_count: u64,
    pub(crate) total_count: u64,
}

/// Aggregate operations supported by the validation table port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationAggregate {
    Sum,
    Mean,
    Max,
    Min,
}

/// Backend-neutral profile facts for rule suggestions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationColumnProfile {
    pub name: String,
    pub row_count: u64,
    pub null_count: u64,
    pub is_numeric: bool,
}

/// Backend-neutral table facts needed by validation rule execution.
pub trait ValidationTable {
    /// Number of rows visible to validation.
    fn row_count(&self) -> Result<u64, crate::definitions::AdvancedValidationError>;

    /// Whether a named column exists.
    fn has_column(
        &self,
        column_name: &str,
    ) -> Result<bool, crate::definitions::AdvancedValidationError>;

    /// Number of null values in a named column.
    fn null_count(
        &self,
        column_name: &str,
    ) -> Result<u64, crate::definitions::AdvancedValidationError>;

    /// Compute a typed aggregate for a named column.
    fn aggregate(
        &self,
        column_name: &str,
        aggregate: ValidationAggregate,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>;

    /// Statistical facts for one column.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "fail-closed unsupported behavior is safe for adapters without statistical capability"
        )
    )]
    fn statistical_metrics(
        &self,
        _column_name: &str,
    ) -> Result<crate::analysisfacts::StatisticalMetrics, crate::definitions::AdvancedValidationError>
    {
        Err(
            crate::definitions::AdvancedValidationError::StatisticalAnalysis(
                "Statistical metrics are unavailable for this table adapter".to_string(),
            ),
        )
    }

    /// Row positions that violate the selected statistical bounds.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "fail-closed unsupported behavior is safe for adapters without outlier capability"
        )
    )]
    fn outlier_indices(
        &self,
        _column_name: &str,
        _bounds: &crate::analysisfacts::StatisticalBounds,
    ) -> Result<Vec<u64>, crate::definitions::AdvancedValidationError> {
        Err(
            crate::definitions::AdvancedValidationError::StatisticalAnalysis(
                "Outlier facts are unavailable for this table adapter".to_string(),
            ),
        )
    }

    /// Column profiles used for deterministic rule suggestions.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "fail-closed unsupported behavior is safe for adapters without profiling capability"
        )
    )]
    fn column_profiles(
        &self,
    ) -> Result<Vec<ValidationColumnProfile>, crate::definitions::AdvancedValidationError> {
        Err(crate::definitions::AdvancedValidationError::DataAccess(
            "Column profiles are unavailable for this table adapter".to_string(),
        ))
    }
}

pub(crate) fn null_rate_from_facts(
    facts: NullRateFacts,
) -> Result<f64, crate::definitions::AdvancedValidationError> {
    if facts.null_count > facts.total_count {
        return Err(crate::definitions::AdvancedValidationError::RuleExecution(
            format!(
                "Null count {} exceeds total row count {}",
                facts.null_count, facts.total_count
            ),
        ));
    }
    if facts.total_count == ZERO_ROWS {
        return Ok(0.0);
    }
    Ok(facts.null_count as f64 / facts.total_count as f64)
}

#[cfg(test)]
mod tests {
    const NULL_COUNT: u64 = 1;
    const TOTAL_COUNT: u64 = 4;
    const ZERO_TOTAL_COUNT: u64 = 0;
    const EXPECTED_NULL_RATE: f64 = 0.25;
    const EXPECTED_EMPTY_RATE: f64 = 0.0;
    const IMPOSSIBLE_NULL_COUNT: u64 = TOTAL_COUNT.saturating_add(1);

    #[test]
    fn null_rate_facts_compute_neutral_rate() {
        let rate = super::null_rate_from_facts(super::NullRateFacts {
            null_count: NULL_COUNT,
            total_count: TOTAL_COUNT,
        });

        let Ok(rate) = rate else {
            panic!("valid table facts should produce a null rate");
        };
        assert_eq!(rate, EXPECTED_NULL_RATE);
    }

    #[test]
    fn null_rate_facts_treat_empty_tables_as_zero_rate() {
        let rate = super::null_rate_from_facts(super::NullRateFacts {
            null_count: ZERO_TOTAL_COUNT,
            total_count: ZERO_TOTAL_COUNT,
        });

        let Ok(rate) = rate else {
            panic!("empty table facts should produce a zero null rate");
        };
        assert_eq!(rate, EXPECTED_EMPTY_RATE);
    }

    #[test]
    fn null_rate_facts_reject_impossible_adapter_counts() {
        let rate = super::null_rate_from_facts(super::NullRateFacts {
            null_count: IMPOSSIBLE_NULL_COUNT,
            total_count: TOTAL_COUNT,
        });

        let Err(error) = rate else {
            panic!("invalid table facts should fail before backend-specific evaluation continues");
        };
        assert!(error.to_string().contains("exceeds total row count"));
    }
}
