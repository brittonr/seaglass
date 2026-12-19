//! Pure multi-input schema conformance and bounded vertical frame concatenation.

type ExecError = super::super::ExecutorError;
type Frame = polars::prelude::DataFrame;

const NO_SUCH_COLUMN_SCHEMA_VALUE: &str = "no such column";

pub(crate) fn append_matching_input_frame(
    combined: &mut Frame,
    next: Frame,
    input_file: &str,
) -> Result<(), ExecError> {
    debug_assert_ne!(input_file.len(), 0);
    if combined.height() == 0 && next.height() > 0 {
        *combined = adopt_column_types(combined, &next)?;
    }
    let next = if next.height() == 0 {
        adopt_column_types(&next, combined)?
    } else {
        next
    };
    let aligned = align_matching_input_schema(combined, next, input_file)?;
    let expected_rows = checked_aggregate_row_count(
        RowCountSum {
            current_rows: combined.height(),
            additional_rows: aligned.height(),
        },
        std::path::Path::new(input_file),
    )?;
    combined.vstack_mut(&aligned).map_err(|error| {
        ExecError::DataLoading(format!(
            "Failed to concatenate input '{input_file}': {error}"
        ))
    })?;
    debug_assert_eq!(
        combined.height(),
        expected_rows,
        "vertical input concatenation must preserve the checked row total"
    );
    Ok(())
}

/// Cast columns of an empty frame to match the corresponding column dtypes in `typed`.
fn adopt_column_types(empty: &Frame, typed: &Frame) -> Result<Frame, ExecError> {
    debug_assert_eq!(empty.height(), 0);
    let columns = empty
        .columns()
        .iter()
        .map(|column| match typed.column(column.name().as_str()) {
            Ok(model) if model.dtype() != column.dtype() => column.cast(model.dtype()),
            Ok(_) | Err(_) => Ok(column.clone()),
        })
        .collect::<polars::prelude::PolarsResult<Vec<_>>>()?;
    Frame::new(0, columns).map_err(ExecError::from)
}

fn align_matching_input_schema(
    expected: &Frame,
    actual: Frame,
    input_file: &str,
) -> Result<Frame, ExecError> {
    debug_assert_ne!(input_file.len(), 0);
    for expected_column in expected.columns() {
        let column_name = expected_column.name().as_str();
        let actual_column = actual.column(column_name).map_err(|_| {
            input_schema_mismatch(SchemaMismatchDetails {
                input_file,
                column: column_name,
                expected: schema_dtype_name(expected_column.dtype()),
                actual: NO_SUCH_COLUMN_SCHEMA_VALUE.to_string(),
            })
        })?;
        if expected_column.dtype() != actual_column.dtype() {
            return Err(input_schema_mismatch(SchemaMismatchDetails {
                input_file,
                column: column_name,
                expected: schema_dtype_name(expected_column.dtype()),
                actual: schema_dtype_name(actual_column.dtype()),
            }));
        }
    }
    for actual_column in actual.columns() {
        let column_name = actual_column.name().as_str();
        if expected.column(column_name).is_err() {
            return Err(input_schema_mismatch(SchemaMismatchDetails {
                input_file,
                column: column_name,
                expected: NO_SUCH_COLUMN_SCHEMA_VALUE.to_string(),
                actual: schema_dtype_name(actual_column.dtype()),
            }));
        }
    }

    let aligned_columns = expected
        .columns()
        .iter()
        .map(|column| actual.column(column.name().as_str()).cloned())
        .collect::<polars::prelude::PolarsResult<Vec<_>>>()?;
    debug_assert_eq!(aligned_columns.len(), expected.width());
    Frame::new(actual.height(), aligned_columns).map_err(ExecError::from)
}

struct SchemaMismatchDetails<'a> {
    input_file: &'a str,
    column: &'a str,
    expected: String,
    actual: String,
}

fn input_schema_mismatch(details: SchemaMismatchDetails<'_>) -> ExecError {
    ExecError::InputSchemaMismatch {
        path: std::path::PathBuf::from(details.input_file),
        column: details.column.to_string(),
        expected: details.expected,
        actual: details.actual,
    }
}

fn schema_dtype_name(dtype: &polars::prelude::DataType) -> String {
    format!("{dtype:?}")
}

#[derive(Debug, Clone, Copy)]
pub(in crate::executor) struct RowCountSum {
    pub(in crate::executor) current_rows: usize,
    pub(in crate::executor) additional_rows: usize,
}

pub(in crate::executor) fn checked_aggregate_row_count(
    counts: RowCountSum,
    path: &std::path::Path,
) -> Result<usize, ExecError> {
    counts
        .current_rows
        .checked_add(counts.additional_rows)
        .ok_or_else(|| {
            let current_u128 = u128::from(super::super::bounds::saturating_usize_to_u64(
                counts.current_rows,
            ));
            let additional_u128 = u128::from(super::super::bounds::saturating_usize_to_u64(
                counts.additional_rows,
            ));
            ExecError::AggregateInputRowLimitExceeded {
                path: path.to_path_buf(),
                requested_rows: current_u128.saturating_add(additional_u128),
                limit_rows: u128::from(super::super::bounds::saturating_usize_to_u64(usize::MAX)),
            }
        })
}
