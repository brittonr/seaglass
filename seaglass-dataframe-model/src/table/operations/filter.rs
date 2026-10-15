/// Describes a column filter condition.
pub struct FilterCondition<'a> {
    pub column_name: &'a str,
    pub operator: &'a str,
    pub value: &'a str,
}

/// Filters a DataFrame based on a simple condition.
pub fn filter_dataframe(
    df: &DataFrame,
    condition: FilterCondition<'_>,
) -> Result<DataFrame, DataFrameError> {
    let column = condition.column_name;
    let operator = condition.operator;
    let value = condition.value;
    debug_assert!(!column.is_empty(), "filter column should not be empty");
    debug_assert!(!operator.is_empty(), "filter operator should not be empty");

    let column_data = df
        .column(column)
        .map_err(|_| DataFrameError::InvalidColumn(column.to_string()))?;

    let mask = match operator {
        "=" | "==" => column_data
            .str()
            .map_err(|_| DataFrameError::InvalidColumn("Column is not string type".to_string()))?
            .equal(value),
        "!=" => column_data
            .str()
            .map_err(|_| DataFrameError::InvalidColumn("Column is not string type".to_string()))?
            .not_equal(value),
        ">" => greater_than_mask(column_data, value)?,
        "<" => less_than_mask(column_data, value)?,
        _ => {
            return Err(DataFrameError::InvalidColumn(format!(
                "Unknown operator: {operator}"
            )));
        }
    };

    df.filter(&mask)
        .map_err(|_| DataFrameError::InvalidColumn("Filter operation failed".to_string()))
}

fn greater_than_mask(column_data: &Column, value: &str) -> Result<BooleanChunked, DataFrameError> {
    let numeric_value = numeric_filter_value(value)?;
    let numeric_col = numeric_filter_column(column_data)?;
    numeric_col
        .f64()
        .map_err(|_| DataFrameError::InvalidColumn("Failed to access numeric data".to_string()))
        .map(|numeric| numeric.gt(numeric_value))
}

fn less_than_mask(column_data: &Column, value: &str) -> Result<BooleanChunked, DataFrameError> {
    let numeric_value = numeric_filter_value(value)?;
    let numeric_col = numeric_filter_column(column_data)?;
    numeric_col
        .f64()
        .map_err(|_| DataFrameError::InvalidColumn("Failed to access numeric data".to_string()))
        .map(|numeric| numeric.lt(numeric_value))
}

fn numeric_filter_value(value: &str) -> Result<f64, DataFrameError> {
    value.parse::<f64>().map_err(|_| {
        DataFrameError::InvalidColumn(format!("Cannot compare non-numeric value: {value}"))
    })
}

fn numeric_filter_column(column_data: &Column) -> Result<Column, DataFrameError> {
    column_data
        .cast(&DataType::Float64)
        .map_err(|_| DataFrameError::InvalidColumn("Column is not numeric type".to_string()))
}

/// Sorts a DataFrame by a column
pub fn sort_dataframe(
    df: &DataFrame,
    column: &str,
    descending: bool,
) -> Result<DataFrame, DataFrameError> {
    df.sort(
        [column],
        SortMultipleOptions::new().with_order_descending(descending),
    )
    .map_err(|_| DataFrameError::InvalidColumn(column.to_string()))
}

/// Gets unique values from a column (useful for filter dropdowns)
pub fn get_unique_values(df: &DataFrame, column: &str) -> Result<Vec<String>, DataFrameError> {
    debug_assert!(
        !column.is_empty(),
        "unique-value column should not be empty"
    );

    let column_data = df
        .column(column)
        .map_err(|_| DataFrameError::InvalidColumn(column.to_string()))?;

    let unique = column_data
        .unique()
        .map_err(|_| DataFrameError::InvalidColumn("Cannot get unique values".to_string()))?;

    let mut values = Vec::with_capacity(unique.len());
    for row_index in 0..unique.len() {
        let value = unique
            .get(row_index)
            .map(|cell_value| cleaned_cell_string(cell_value.to_string()))
            .unwrap_or_else(|_| NULL_STRING_VALUE.to_string());
        values.push(value);
    }

    values.sort();
    debug_assert!(
        values.windows(2).all(|window| window[0] <= window[1]),
        "unique values should be sorted"
    );
    Ok(values)
}

fn cleaned_cell_string(string_value: String) -> String {
    strip_wrapping_double_quotes(&string_value).to_string()
}

fn strip_wrapping_double_quotes(value: &str) -> &str {
    value
        .strip_prefix('"')
        .and_then(|trimmed| trimmed.strip_suffix('"'))
        .unwrap_or(value)
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked platform-width conversion uses runtime TryFrom diagnostics"
    )
)]
fn size_to_u32(element_count: usize, label: &str) -> u32 {
    match u32::try_from(element_count) {
        Ok(value) => value,
        Err(error) => {
            debug_assert!(false, "{label} should fit into u32 metadata: {error}");
            u32::MAX
        }
    }
}
