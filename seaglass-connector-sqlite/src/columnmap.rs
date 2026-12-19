// Typed conversion of materialized SQLite result columns into Polars columns.

/// Context for naming the first offending value of a column.
#[derive(Debug, Clone, Copy)]
struct SqliteMappingContext<'a> {
    owner: &'a str,
    column: &'a SqliteResultColumn,
    mapped: SqliteMappedType,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "refusals build owned diagnostics, which is not const-compatible"
    )
)]
impl SqliteMappingContext<'_> {
    fn refuse(&self, row: usize, cell: &SqliteCell) -> TransformRegistryError {
        let row_number = row.saturating_add(1);
        let remedy = if self.column.as_text {
            "the value is not valid UTF-8 text"
        } else {
            "list the column in text_columns to read it as text"
        };
        local_endpoint_failed(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            format!(
                "SQLite {} column {} row {row_number} holds a {} value, but the {} column maps to {}; {remedy}",
                self.owner,
                self.column.name,
                cell.storage_class(),
                self.column.affinity.label(),
                self.mapped.label(),
            ),
        )
    }

    fn int64(&self, row: usize, cell: &SqliteCell) -> RegistryResult<Option<i64>> {
        match cell {
            SqliteCell::Null => Ok(None),
            SqliteCell::Integer(number) => Ok(Some(*number)),
            SqliteCell::Real(_) | SqliteCell::Text(_) | SqliteCell::Blob(_) => {
                Err(self.refuse(row, cell))
            }
        }
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::platform_dependent_cast,
            reason = "the integer is bounded to +/-2^53 first, so the f64 conversion is exact"
        )
    )]
    fn float64(&self, row: usize, cell: &SqliteCell) -> RegistryResult<Option<f64>> {
        match cell {
            SqliteCell::Null => Ok(None),
            SqliteCell::Real(number) => Ok(Some(*number)),
            SqliteCell::Integer(number)
                if number.unsigned_abs() <= LOCAL_SQLITE_MAX_EXACT_F64_INTEGER.unsigned_abs() =>
            {
                Ok(Some(*number as f64))
            }
            SqliteCell::Integer(_) | SqliteCell::Text(_) | SqliteCell::Blob(_) => {
                Err(self.refuse(row, cell))
            }
        }
    }

    fn utf8(&self, row: usize, cell: &SqliteCell) -> RegistryResult<Option<String>> {
        match (cell, self.column.as_text) {
            (SqliteCell::Null, _) => Ok(None),
            (SqliteCell::Text(bytes), _) | (SqliteCell::Blob(bytes), true) => {
                String::from_utf8(bytes.clone())
                    .map(Some)
                    .map_err(|_| self.refuse(row, cell))
            }
            (SqliteCell::Integer(number), true) => Ok(Some(number.to_string())),
            (SqliteCell::Real(number), true) => Ok(Some(number.to_string())),
            (SqliteCell::Integer(_) | SqliteCell::Real(_) | SqliteCell::Blob(_), false) => {
                Err(self.refuse(row, cell))
            }
        }
    }

    fn binary(&self, row: usize, cell: &SqliteCell) -> RegistryResult<Option<Vec<u8>>> {
        match cell {
            SqliteCell::Null => Ok(None),
            SqliteCell::Blob(bytes) => Ok(Some(bytes.clone())),
            SqliteCell::Integer(_) | SqliteCell::Real(_) | SqliteCell::Text(_) => {
                Err(self.refuse(row, cell))
            }
        }
    }
}

fn map_cells<T>(
    column: &SqliteResultColumn,
    convert: impl Fn(usize, &SqliteCell) -> RegistryResult<Option<T>>,
) -> RegistryResult<Vec<Option<T>>> {
    column
        .cells
        .iter()
        .enumerate()
        .map(|(row, cell)| convert(row, cell))
        .collect()
}

/// Convert one result column into a typed Polars column, refusing the first mismatch.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every mapped type must choose its Polars series constructor explicitly"
    )
)]
fn sqlite_column_to_polars(
    owner: &str,
    column: &SqliteResultColumn,
) -> RegistryResult<(polars::prelude::Column, FieldSchema)> {
    use polars::prelude::{IntoColumn, NamedFrom, Series};

    debug_assert!(!owner.is_empty());
    debug_assert!(!column.name.is_empty());
    let mapped = column.mapped_type();
    let context = SqliteMappingContext {
        owner,
        column,
        mapped,
    };
    let name = column.name.as_str().into();
    let series = match mapped {
        SqliteMappedType::Int64 => {
            Series::new(name, map_cells(column, |row, cell| context.int64(row, cell))?)
        }
        SqliteMappedType::Float64 => {
            Series::new(name, map_cells(column, |row, cell| context.float64(row, cell))?)
        }
        SqliteMappedType::Utf8 => {
            Series::new(name, map_cells(column, |row, cell| context.utf8(row, cell))?)
        }
        SqliteMappedType::Binary => {
            Series::new(name, map_cells(column, |row, cell| context.binary(row, cell))?)
        }
    };
    let field = FieldSchema {
        name: column.name.clone(),
        data_type: mapped.abi(),
        nullable: true,
    };
    Ok((series.into_column(), field))
}
