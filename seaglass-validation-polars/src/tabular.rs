//! Polars implementation of the validation table port.

use polars::prelude::ChunkAgg;
use seaglass_validation_core::validation::ValidationTable;

pub struct PolarsValidationTable<'a> {
    dataframe: &'a polars::prelude::DataFrame,
}

impl<'a> PolarsValidationTable<'a> {
    pub fn new(dataframe: &'a polars::prelude::DataFrame) -> Self {
        Self { dataframe }
    }

    fn column(
        &self,
        column_name: &str,
    ) -> Result<&polars::prelude::Series, seaglass_validation_core::advanced::AdvancedValidationError>
    {
        let column = self.dataframe.column(column_name).map_err(|_| {
            seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(format!(
                "Column {column_name} not found"
            ))
        })?;
        Ok(column.as_materialized_series())
    }

    const fn operation_name(
        aggregate: seaglass_validation_core::validation::ValidationAggregate,
    ) -> &'static str {
        match aggregate {
            seaglass_validation_core::validation::ValidationAggregate::Sum => "sum",
            seaglass_validation_core::validation::ValidationAggregate::Mean => "mean",
            seaglass_validation_core::validation::ValidationAggregate::Max => "max",
            seaglass_validation_core::validation::ValidationAggregate::Min => "min",
        }
    }

    fn missing_extremum(
        aggregate: seaglass_validation_core::validation::ValidationAggregate,
    ) -> seaglass_validation_core::advanced::AdvancedValidationError {
        seaglass_validation_core::advanced::AdvancedValidationError::RuleExecution(format!(
            "No {} value found",
            Self::operation_name(aggregate)
        ))
    }

    fn compute_min_or_max(
        series: &polars::prelude::Series,
        aggregate: seaglass_validation_core::validation::ValidationAggregate,
    ) -> Result<
        seaglass_validation_core::advanced::ValidationValue,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        let is_max = aggregate == seaglass_validation_core::validation::ValidationAggregate::Max;
        match series.dtype() {
            polars::prelude::DataType::Float32 => {
                let values = series.f32().map_err(|_| {
                    seaglass_validation_core::advanced::AdvancedValidationError::RuleExecution(
                        "Float32 column conversion failed".to_string(),
                    )
                })?;
                let value = if is_max { values.max() } else { values.min() };
                value
                    .map(|value| {
                        seaglass_validation_core::advanced::ValidationValue::Float(f64::from(value))
                    })
                    .ok_or_else(|| Self::missing_extremum(aggregate))
            }
            polars::prelude::DataType::Float64 => {
                let values = series.f64().map_err(|_| {
                    seaglass_validation_core::advanced::AdvancedValidationError::RuleExecution(
                        "Float64 column conversion failed".to_string(),
                    )
                })?;
                let value = if is_max { values.max() } else { values.min() };
                value
                    .map(seaglass_validation_core::advanced::ValidationValue::Float)
                    .ok_or_else(|| Self::missing_extremum(aggregate))
            }
            polars::prelude::DataType::Int32 => {
                let values = series.i32().map_err(|_| {
                    seaglass_validation_core::advanced::AdvancedValidationError::RuleExecution(
                        "Int32 column conversion failed".to_string(),
                    )
                })?;
                let value = if is_max { values.max() } else { values.min() };
                value
                    .map(|value| {
                        seaglass_validation_core::advanced::ValidationValue::Integer(i64::from(
                            value,
                        ))
                    })
                    .ok_or_else(|| Self::missing_extremum(aggregate))
            }
            polars::prelude::DataType::Int64 => {
                let values = series.i64().map_err(|_| {
                    seaglass_validation_core::advanced::AdvancedValidationError::RuleExecution(
                        "Int64 column conversion failed".to_string(),
                    )
                })?;
                let value = if is_max { values.max() } else { values.min() };
                value
                    .map(seaglass_validation_core::advanced::ValidationValue::Integer)
                    .ok_or_else(|| Self::missing_extremum(aggregate))
            }
            _ => Err(
                seaglass_validation_core::advanced::AdvancedValidationError::RuleExecution(
                    format!(
                        "Unsupported data type for {}",
                        Self::operation_name(aggregate)
                    ),
                ),
            ),
        }
    }
}

impl ValidationTable for PolarsValidationTable<'_> {
    fn row_count(
        &self,
    ) -> Result<u64, seaglass_validation_core::advanced::AdvancedValidationError> {
        u64::try_from(self.dataframe.height()).map_err(|error| {
            seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(format!(
                "Row count overflow: {error}"
            ))
        })
    }

    fn has_column(
        &self,
        column_name: &str,
    ) -> Result<bool, seaglass_validation_core::advanced::AdvancedValidationError> {
        Ok(self.dataframe.column(column_name).is_ok())
    }

    fn null_count(
        &self,
        column_name: &str,
    ) -> Result<u64, seaglass_validation_core::advanced::AdvancedValidationError> {
        u64::try_from(self.column(column_name)?.null_count()).map_err(|error| {
            seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(format!(
                "Null count overflow: {error}"
            ))
        })
    }

    fn aggregate(
        &self,
        column_name: &str,
        aggregate: seaglass_validation_core::validation::ValidationAggregate,
    ) -> Result<
        seaglass_validation_core::advanced::ValidationValue,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        let series = self.column(column_name)?;
        match aggregate {
            seaglass_validation_core::validation::ValidationAggregate::Sum => series
                .sum::<f64>()
                .map(seaglass_validation_core::advanced::ValidationValue::Float)
                .map_err(|_| {
                    seaglass_validation_core::advanced::AdvancedValidationError::RuleExecution(
                        "Cannot compute sum for non-numeric column".to_string(),
                    )
                }),
            seaglass_validation_core::validation::ValidationAggregate::Mean => series
                .mean()
                .map(seaglass_validation_core::advanced::ValidationValue::Float)
                .ok_or_else(|| {
                    seaglass_validation_core::advanced::AdvancedValidationError::RuleExecution(
                        "Cannot compute mean for non-numeric column".to_string(),
                    )
                }),
            seaglass_validation_core::validation::ValidationAggregate::Max
            | seaglass_validation_core::validation::ValidationAggregate::Min => {
                Self::compute_min_or_max(series, aggregate)
            }
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "ValidationTable trait methods cannot be declared const on the pinned compiler"
        )
    )]
    fn statistical_metrics(
        &self,
        column_name: &str,
    ) -> Result<
        seaglass_validation_core::advanced::StatisticalMetrics,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        crate::analysis::StatisticalAnalyzer::analyze_column(self.dataframe, column_name)
    }

    fn outlier_indices(
        &self,
        column_name: &str,
        bounds: &seaglass_validation_core::advanced::StatisticalBounds,
    ) -> Result<Vec<u64>, seaglass_validation_core::advanced::AdvancedValidationError> {
        crate::analysis::StatisticalAnalyzer::detect_outliers(self.column(column_name)?, bounds)
    }

    fn column_profiles(
        &self,
    ) -> Result<
        Vec<seaglass_validation_core::validation::backend::ValidationColumnProfile>,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        let mut profiles = Vec::with_capacity(self.dataframe.width());
        for column in self.dataframe.columns() {
            profiles.push(
                seaglass_validation_core::validation::backend::ValidationColumnProfile {
                    name: column.name().as_str().to_string(),
                    row_count: u64::try_from(column.len()).map_err(|error| {
                        seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(
                            format!("Column row count overflow: {error}"),
                        )
                    })?,
                    null_count: u64::try_from(column.null_count()).map_err(|error| {
                        seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(
                            format!("Column null count overflow: {error}"),
                        )
                    })?,
                    is_numeric: column.dtype().is_numeric(),
                },
            );
        }
        Ok(profiles)
    }
}
