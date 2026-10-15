use super::model::*;
use polars::prelude::*;

/// Helper: Build final DataFrame from table rows
pub(super) fn read_excel_from_buffer_build_dataframe(
    table_rows: &[Vec<calamine::Data>],
) -> Result<DataFrame, PolarsError> {
    debug_assert!(
        table_rows.len() > HEADER_ROW_COUNT,
        "table should have headers + data rows"
    );

    // Infer the column types (Int, Float, or String).
    let inferred_types = infer_column_types(table_rows);

    // Build the `DataFrame`.
    let headers = &table_rows[0]; // first row is headers
    let data_rows = &table_rows[HEADER_ROW_COUNT..];
    let mut columns = Vec::with_capacity(headers.len());

    debug_assert!(!headers.is_empty(), "headers should not be empty");
    debug_assert!(!data_rows.is_empty(), "data rows should not be empty");

    for (column_index, header_cell) in headers.iter().enumerate() {
        let series = create_polars_series(
            data_rows,
            column_index,
            header_cell,
            inferred_types[column_index],
        )?;
        columns.push(series);
    }

    let height = data_rows.len();
    let column_objects: Vec<Column> = columns.into_iter().map(|s| s.into()).collect();
    let dataframe = DataFrame::new(height, column_objects).map_err(|e| {
        PolarsError::ComputeError(format!("Failed to create DataFrame: {e}").into())
    })?;

    debug_assert_eq!(
        dataframe.height(),
        data_rows.len(),
        "DataFrame height should match data rows"
    );
    debug_assert_eq!(
        dataframe.width(),
        headers.len(),
        "DataFrame width should match headers"
    );

    Ok(dataframe)
}

/// Performs naive inference for column types based on the content of each cell
pub(super) fn infer_column_types(rows: &[Vec<calamine::Data>]) -> Vec<InferredType> {
    if rows.is_empty() {
        return vec![];
    }

    debug_assert!(!rows.is_empty(), "type inference needs rows");
    debug_assert!(!rows[0].is_empty(), "type inference needs header cells");

    let data_rows = &rows[HEADER_ROW_COUNT..];

    let column_count = rows[0].len();
    let mut col_types = Vec::with_capacity(column_count);

    for column_index in 0..column_count {
        let mut is_int_col = true; // Still possible to be Int
        let mut is_float_col = true; // Still possible to be Float

        for row in data_rows {
            match row.get(column_index) {
                Some(calamine::Data::Float(f)) => {
                    // If we find a float with a non-zero fractional part,
                    // it's no longer purely integer.
                    if *f != f.floor() {
                        is_int_col = false;
                    }
                }
                Some(calamine::Data::Int(_)) => {
                    // This is still fine for either Int or Float
                }
                // Anything else means it is not numeric.
                Some(
                    calamine::Data::String(_)
                    | calamine::Data::Bool(_)
                    | calamine::Data::DateTime(_)
                    | calamine::Data::DateTimeIso(_)
                    | calamine::Data::DurationIso(_)
                    | calamine::Data::Error(_)
                    | calamine::Data::Empty,
                )
                | None => {
                    is_int_col = false;
                    is_float_col = false;
                    break;
                }
            }
        }

        let inferred = if is_int_col {
            InferredType::Int
        } else if is_float_col {
            InferredType::Float
        } else {
            InferredType::String
        };

        col_types.push(inferred);
    }

    debug_assert_eq!(
        col_types.len(),
        column_count,
        "inferred type count should match column count"
    );
    col_types
}

/// Create a single Polars `Series` by reading data from one column of a 2D matrix of `calamine::Data`.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every inferred column type requires an explicit Polars materialization policy"
    )
)]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::allocation_in_loop,
        reason = "the output string series owns one String for each source row"
    )
)]
pub(super) fn create_polars_series(
    rows: &[Vec<calamine::Data>],
    column_index: usize,
    header_cell: &calamine::Data,
    col_type: InferredType,
) -> Result<Series, PolarsError> {
    let header: String = match header_cell {
        calamine::Data::String(s) => s.clone(),
        other => other.to_string(),
    };

    debug_assert!(
        !header.is_empty(),
        "Excel column header should not be empty"
    );
    debug_assert!(
        header.is_char_boundary(header.len()),
        "Excel column header should be valid UTF-8"
    );

    match col_type {
        // If column type is inferred as integer, gather all cells as i64,
        // flooring any floats and treating invalid data as 0.
        InferredType::Int => {
            let mut col_data = Vec::with_capacity(rows.len());
            for row in rows {
                let value = match row.get(column_index) {
                    Some(calamine::Data::Int(i)) => *i,
                    Some(calamine::Data::Float(f)) => f.floor() as i64,
                    Some(
                        calamine::Data::String(_)
                        | calamine::Data::Bool(_)
                        | calamine::Data::DateTime(_)
                        | calamine::Data::DateTimeIso(_)
                        | calamine::Data::DurationIso(_)
                        | calamine::Data::Error(_)
                        | calamine::Data::Empty,
                    )
                    | None => EMPTY_INTEGER_CELL_VALUE,
                };
                col_data.push(value);
            }
            Ok(Series::new(header.as_str().into(), col_data))
        }

        // If inferred as float, gather all cells as f64, converting ints
        // and treating invalid data as NaN.
        InferredType::Float => {
            let mut col_data = Vec::with_capacity(rows.len());
            for row in rows {
                let value = match row.get(column_index) {
                    Some(calamine::Data::Float(f)) => *f,
                    Some(calamine::Data::Int(i)) => *i as f64,
                    Some(
                        calamine::Data::String(_)
                        | calamine::Data::Bool(_)
                        | calamine::Data::DateTime(_)
                        | calamine::Data::DateTimeIso(_)
                        | calamine::Data::DurationIso(_)
                        | calamine::Data::Error(_)
                        | calamine::Data::Empty,
                    )
                    | None => f64::NAN,
                };
                col_data.push(value);
            }
            Ok(Series::new(header.as_str().into(), col_data))
        }

        // If inferred as string, convert each cell to a `String`.
        InferredType::String => {
            let mut col_data = Vec::with_capacity(rows.len());
            for row in rows {
                match row.get(column_index) {
                    Some(cell) => col_data.push(cell.to_string()),
                    None => col_data.push(String::new()),
                }
            }
            Ok(Series::new(header.as_str().into(), col_data))
        }
    }
}
