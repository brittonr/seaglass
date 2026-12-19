//! Validation reports from the model owner with a Polars conversion extension.

pub use seaglass_types::pipeline::validation_report::LogEntry;
pub use seaglass_types::pipeline::validation_report::LogLevel;
pub use seaglass_types::pipeline::validation_report::ValidationReport;
pub use seaglass_types::pipeline::validation_report::ValidationReportBoundaryError;
pub use seaglass_types::pipeline::validation_report::ValidationReportBoundaryOwner;
pub use seaglass_types::pipeline::validation_report::ValidationReportIssueCounts;
pub use seaglass_types::pipeline::validation_report::ValidationReportSummaryFacts;

use polars::prelude::*;
type ErrorRecord = seaglass_types::pipeline::validation_error::ValidationErrorRecord;

/// Extension: export sampled validation errors as a DataFrame for analysis.
/// Use `issue_counts` and `omitted_issue_counts` to distinguish samples from totals.
pub trait ValidationReportDataFrame {
    fn to_dataframe(&self) -> Result<DataFrame, PolarsError>;
}

impl ValidationReportDataFrame for ValidationReport {
    fn to_dataframe(&self) -> Result<DataFrame, PolarsError> {
        let node_ids: Vec<&str> = self.errors.iter().map(|error| error.node_id()).collect();
        let node_names: Vec<&str> = self.errors.iter().map(|error| error.node_name()).collect();
        let columns: Vec<&str> = self
            .errors
            .iter()
            .map(|error| match error {
                ErrorRecord::RowLevel { column, .. } => column.as_str(),
                ErrorRecord::AggregateLevel { .. } => "aggregate",
            })
            .collect();
        let rows: Vec<Option<i32>> = self
            .errors
            .iter()
            .map(|error| match error {
                ErrorRecord::RowLevel { row, .. } => row.map(|value| value as i32),
                ErrorRecord::AggregateLevel { .. } => None,
            })
            .collect();
        let original_rows: Vec<Option<i32>> = self
            .errors
            .iter()
            .map(|error| match error {
                ErrorRecord::RowLevel { original_row, .. } => {
                    original_row.map(|value| value as i32)
                }
                ErrorRecord::AggregateLevel { .. } => None,
            })
            .collect();
        let values: Vec<&str> = self
            .errors
            .iter()
            .map(|error| match error {
                ErrorRecord::RowLevel { value, .. } => value.as_deref().unwrap_or("N/A"),
                ErrorRecord::AggregateLevel { .. } => "aggregate",
            })
            .collect();
        let conditions: Vec<&str> = self.errors.iter().map(|error| error.condition()).collect();
        let messages: Vec<&str> = self.errors.iter().map(|error| error.message()).collect();

        let dataframe = df![
            "node_id" => node_ids,
            "node_name" => node_names,
            "column" => columns,
            "row" => rows,
            "original_row" => original_rows,
            "value" => values,
            "condition" => conditions,
            "message" => messages,
        ]?;

        Ok(dataframe)
    }
}
