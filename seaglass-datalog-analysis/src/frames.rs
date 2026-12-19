//! Polars adapter: extract a finite [`crate::snapshot::Relation`] from an
//! already materialized `DataFrame`. The evaluator never sees Polars types.
//!
//! Integer columns of width up to 32 bits (signed or unsigned) and `Int64`
//! map to `Int`; `UInt64` cells above `i64::MAX` become `Unavailable`. `String`
//! maps to `Text` and `Boolean` to `Bool`. Polars nulls become `Null`. Every
//! other dtype is refused.

/// Which frame columns to extract, in relation column order.
#[derive(Debug, Clone, Copy)]
pub struct FrameColumns<'a> {
    /// Source column name and declared type per relation column.
    pub columns: &'a [(&'a str, crate::domain::ValueType)],
    /// Optional column holding each row's original row index.
    pub original_row_column: Option<&'a str>,
    /// Fact-schema version to stamp on the relation.
    pub schema_version: u32,
}

/// Why a frame could not be extracted. Messages never quote cell values.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum ExtractionError {
    /// The frame has no column of this name.
    MissingColumn { column: String },
    /// The column's dtype is outside the supported mapping.
    UnsupportedDtype { column: String, dtype: String },
    /// The column's dtype does not map to the declared type.
    TypeMismatch { column: String },
    /// The original-row column is not a non-null, non-negative integer column.
    OriginalRow { column: String },
    /// The extracted rows do not form a valid relation.
    Shape(crate::errors::ShapeError),
}

type Extracted<T> = Result<T, ExtractionError>;

/// Extract `spec.columns` from `frame` as one relation snapshot.
pub fn extract(
    frame: &polars::prelude::DataFrame,
    spec: &FrameColumns<'_>,
) -> Extracted<crate::snapshot::Relation> {
    let height = frame.height();
    let mut cells: Vec<Vec<crate::domain::Value>> =
        vec![Vec::with_capacity(spec.columns.len()); height];
    for (name, declared) in spec.columns {
        let values = column_values(&series(frame, name)?, name, *declared)?;
        debug_assert_eq!(values.len(), height);
        for (row, value) in cells.iter_mut().zip(values) {
            row.push(value);
        }
    }
    let original_rows = match spec.original_row_column {
        Some(name) => original_rows(frame, name)?,
        None => vec![None; height],
    };
    debug_assert_eq!(original_rows.len(), height);
    let rows = cells
        .into_iter()
        .zip(original_rows)
        .map(|(values, original_row)| crate::snapshot::Row {
            values,
            original_row,
        })
        .collect();
    let columns = spec.columns.iter().map(|(_, declared)| *declared).collect();
    crate::snapshot::Relation::new(columns, spec.schema_version, rows)
        .map_err(ExtractionError::Shape)
}

fn series(frame: &polars::prelude::DataFrame, name: &str) -> Extracted<polars::prelude::Series> {
    frame
        .column(name)
        .map(|column| column.as_materialized_series().clone())
        .map_err(|_| ExtractionError::MissingColumn {
            column: name.to_string(),
        })
}

fn mismatch(name: &str) -> ExtractionError {
    ExtractionError::TypeMismatch {
        column: name.to_string(),
    }
}

fn column_values(
    series: &polars::prelude::Series,
    name: &str,
    declared: crate::domain::ValueType,
) -> Extracted<Vec<crate::domain::Value>> {
    let dtype = series.dtype();
    let source = source_type(dtype).ok_or_else(|| ExtractionError::UnsupportedDtype {
        column: name.to_string(),
        dtype: dtype.to_string(),
    })?;
    if source != declared {
        return Err(mismatch(name));
    }
    if matches!(dtype, polars::prelude::DataType::UInt64) {
        let chunked = series.u64().map_err(|_| mismatch(name))?;
        return Ok(chunked.iter().map(unsigned_cell).collect());
    }
    typed_values(series, name, declared)
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "the fragment type set is closed; a new variant must choose its extraction"
    )
)]
fn typed_values(
    series: &polars::prelude::Series,
    name: &str,
    declared: crate::domain::ValueType,
) -> Extracted<Vec<crate::domain::Value>> {
    debug_assert_ne!(name, "");
    let cell = |value: Option<crate::domain::Value>| value.unwrap_or(crate::domain::Value::Null);
    let values: Vec<crate::domain::Value> = match declared {
        crate::domain::ValueType::Int => {
            let widened = series
                .strict_cast(&polars::prelude::DataType::Int64)
                .map_err(|_| mismatch(name))?;
            let chunked = widened.i64().map_err(|_| mismatch(name))?;
            chunked
                .iter()
                .map(|value| cell(value.map(crate::domain::Value::Int)))
                .collect()
        }
        crate::domain::ValueType::Text => {
            let chunked = series.str().map_err(|_| mismatch(name))?;
            chunked
                .iter()
                .map(|value| cell(value.map(crate::domain::Value::text)))
                .collect()
        }
        crate::domain::ValueType::Bool => {
            let chunked = series.bool().map_err(|_| mismatch(name))?;
            chunked
                .iter()
                .map(|value| cell(value.map(crate::domain::Value::Bool)))
                .collect()
        }
        crate::domain::ValueType::Record => return Err(mismatch(name)),
    };
    debug_assert_eq!(values.len(), series.len());
    Ok(values)
}

fn unsigned_cell(cell: Option<u64>) -> crate::domain::Value {
    cell.map_or(crate::domain::Value::Null, |number| {
        i64::try_from(number).map_or(crate::domain::Value::Unavailable, crate::domain::Value::Int)
    })
}

/// The fragment type a dtype extracts to, if supported.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "the family scan iterates a table and compares Polars dtypes, neither of which is const-callable"
    )
)]
fn source_type(dtype: &polars::prelude::DataType) -> Option<crate::domain::ValueType> {
    let is_integer = matches!(
        dtype,
        polars::prelude::DataType::Int8
            | polars::prelude::DataType::Int16
            | polars::prelude::DataType::Int32
            | polars::prelude::DataType::Int64
            | polars::prelude::DataType::UInt8
            | polars::prelude::DataType::UInt16
            | polars::prelude::DataType::UInt32
            | polars::prelude::DataType::UInt64
    );
    let is_text = matches!(dtype, polars::prelude::DataType::String);
    let is_bool = matches!(dtype, polars::prelude::DataType::Boolean);
    let families = [is_integer, is_text, is_bool]
        .iter()
        .filter(|is_family| **is_family)
        .count();
    debug_assert!(
        families <= 1,
        "a dtype belongs to at most one fragment family"
    );
    let mapped = [
        (is_integer, crate::domain::ValueType::Int),
        (is_text, crate::domain::ValueType::Text),
        (is_bool, crate::domain::ValueType::Bool),
    ]
    .into_iter()
    .find_map(|(is_source, ty)| is_source.then_some(ty));
    debug_assert_eq!(mapped.is_some(), families == 1);
    mapped
}

fn original_rows(frame: &polars::prelude::DataFrame, name: &str) -> Extracted<Vec<Option<u64>>> {
    let refuse = || ExtractionError::OriginalRow {
        column: name.to_string(),
    };
    let series = series(frame, name)?;
    if source_type(series.dtype()) != Some(crate::domain::ValueType::Int) {
        return Err(refuse());
    }
    let widened = series
        .strict_cast(&polars::prelude::DataType::UInt64)
        .map_err(|_| refuse())?;
    let chunked = widened.u64().map_err(|_| refuse())?;
    chunked
        .iter()
        .map(|cell| cell.map(Some).ok_or_else(refuse))
        .collect()
}
