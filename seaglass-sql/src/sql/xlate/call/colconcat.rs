// Pure CONCAT, REPEAT-list, and string-list literal column helpers.

fn concat_list_columns(columns: &[Column], row_count: usize) -> PolarsResult<Column> {
    let mut element_dtype: Option<DataType> = None;
    for column in columns {
        if let DataType::List(inner) = column.dtype() {
            element_dtype = Some(match element_dtype {
                None => inner.as_ref().clone(),
                Some(current) => polars_core::utils::try_get_supertype(&current, inner.as_ref())?,
            });
        }
    }
    let resolved_dtype = element_dtype.unwrap_or(DataType::Null);
    let mut lists = Vec::with_capacity(columns.len());
    for column in columns {
        lists.push(column.cast(&DataType::List(Box::new(resolved_dtype.clone())))?);
    }
    let mut rows = Vec::with_capacity(row_count);
    for row_idx in 0..row_count {
        let mut combined = Series::new_empty(PlSmallStr::EMPTY, &resolved_dtype);
        for list in &lists {
            let series = if list.len() == 1 {
                list.list()?.get_as_series(0)
            } else {
                list.list()?.get_as_series(row_idx)
            };
            if let Some(series) = series {
                combined.append(&series)?;
            }
        }
        rows.push(Some(combined));
    }
    debug_assert_eq!(rows.len(), row_count);
    debug_assert_ne!(columns.len(), 0);
    let mut result = ListChunked::from_iter(rows);
    result.rename(columns[0].name().clone());
    Ok(result.into_column())
}

fn concat_arguments(columns: &[Column]) -> PolarsResult<Column> {
    let is_list_input = columns
        .iter()
        .any(|col| matches!(col.dtype(), DataType::List(_)));
    if is_list_input
        && columns
            .iter()
            .any(|col| !matches!(col.dtype(), DataType::List(_) | DataType::Null))
    {
        return Err(PolarsError::SchemaMismatch(
            "CONCAT cannot mix lists with other values".into(),
        ));
    }
    let row_count = columns
        .iter()
        .map(Column::len)
        .filter(|len| *len != 1)
        .max()
        .unwrap_or(1);
    if columns
        .iter()
        .any(|col| col.len() != 1 && col.len() != row_count)
    {
        return Err(PolarsError::ShapeMismatch(
            "CONCAT arguments must have matching lengths or be scalar".into(),
        ));
    }
    if is_list_input {
        return concat_list_columns(columns, row_count);
    }
    let mut strings = Vec::with_capacity(columns.len());
    for column in columns {
        let text = column.cast(&DataType::String)?;
        strings.push(text.str()?.clone());
    }
    let mut builder = StringChunkedBuilder::new(columns[0].name().clone(), row_count);
    let mut buffer = String::new();
    for row_idx in 0..row_count {
        buffer.clear();
        for text in &strings {
            let value = if text.len() == 1 {
                text.get(0)
            } else {
                text.get(row_idx)
            };
            if let Some(value) = value {
                buffer.push_str(value);
            }
        }
        builder.append_value(&buffer);
    }
    debug_assert_eq!(strings.len(), columns.len());
    debug_assert_ne!(columns.len(), 0);
    Ok(builder.finish().into_column())
}

fn repeat_list_column(values: &Column, counts: &Int64Chunked) -> PolarsResult<Column> {
    let lists = values.list()?;
    let row_count = if lists.len() == 1 {
        counts.len()
    } else {
        lists.len()
    };
    if (lists.len() != row_count && lists.len() != 1)
        || (counts.len() != row_count && counts.len() != 1)
    {
        return Err(PolarsError::ShapeMismatch(
            "REPEAT arguments must have matching lengths or be scalar".into(),
        ));
    }
    let scalar_list = if lists.len() == 1 {
        lists.get_as_series(0)
    } else {
        None
    };
    let scalar_count = if counts.len() == 1 {
        counts.get(0)
    } else {
        None
    };
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let inner = if lists.len() == 1 {
            scalar_list.clone()
        } else {
            lists.get_as_series(idx)
        };
        let count_opt = if counts.len() == 1 {
            scalar_count
        } else {
            counts.get(idx)
        };
        let (Some(inner), Some(raw_count)) = (inner, count_opt) else {
            rows.push(None);
            continue;
        };
        let repeat_count = usize::try_from(raw_count)
            .map_err(|_| PolarsError::ComputeError("REPEAT count is too large".into()))?;
        let _ = inner
            .len()
            .checked_mul(repeat_count)
            .filter(|len| isize::try_from(*len).is_ok())
            .ok_or_else(|| {
                PolarsError::ComputeError("SQL list result exceeds maximum capacity".into())
            })?;
        let mut repeated = Series::new_empty(inner.name().clone(), inner.dtype());
        for _ in 0..repeat_count {
            repeated.append(&inner)?;
        }
        rows.push(Some(repeated));
    }
    debug_assert_eq!(rows.len(), row_count);
    let mut result = ListChunked::from_iter(rows);
    result.rename(values.name().clone());
    Ok(result.into_column())
}

fn string_list_literal(values: &[&str]) -> Expr {
    let series = Series::new(PlSmallStr::EMPTY, values);
    let list = ListChunked::from_iter([Some(series)]).into_series();
    lit(list)
}

fn cross_product_values(left: &Series, right: &Series) -> PolarsResult<[f64; 3]> {
    let left_vals = list_metric_values(left, "left")?;
    let right_vals = list_metric_values(right, "right")?;
    if left_vals.len() != 3 || right_vals.len() != 3 {
        return Err(PolarsError::ComputeError(
            format!(
                "array_cross_product: both lists must have length 3, got '{}' and '{}'",
                left_vals.len(),
                right_vals.len()
            )
            .into(),
        ));
    }
    Ok([
        left_vals[1] * right_vals[2] - left_vals[2] * right_vals[1],
        left_vals[2] * right_vals[0] - left_vals[0] * right_vals[2],
        left_vals[0] * right_vals[1] - left_vals[1] * right_vals[0],
    ])
}

fn cross_product_column(left: &Column, right: &Column) -> PolarsResult<Column> {
    let left_lists = left.as_materialized_series().list()?;
    let right_lists = right.as_materialized_series().list()?;
    if left_lists.len() != right_lists.len() {
        return Err(PolarsError::ShapeMismatch(
            format!(
                "array_cross_product: list inputs must have the same number of rows, got '{}' and '{}'",
                left_lists.len(),
                right_lists.len()
            )
            .into(),
        ));
    }
    let mut output: Vec<Option<Series>> = Vec::with_capacity(left_lists.len());
    for idx in 0..left_lists.len() {
        let (Some(left_series), Some(right_series)) = (
            left_lists.get_as_series(idx),
            right_lists.get_as_series(idx),
        ) else {
            output.push(None);
            continue;
        };
        let vals = cross_product_values(&left_series, &right_series)?;
        output.push(Some(Series::new(PlSmallStr::EMPTY, vals)));
    }
    debug_assert_eq!(output.len(), left_lists.len());
    let mut series = ListChunked::from_iter(output).into_series();
    series.rename(left.name().clone());
    Ok(series.into_column())
}

fn translate_cross_product(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if [0, 1]
        .into_iter()
        .filter_map(|idx| function_argument_expr(func, idx))
        .any(expression_is_null_literal)
    {
        return Ok(lit(NULL).cast(DataType::List(Box::new(DataType::Float64))));
    }
    let args = translate_function_extract_args(func, now_utc)?;
    require_args("ARRAY_CROSS_PRODUCT", &args, 2)?;
    debug_assert_eq!(args.len(), 2);
    debug_assert_ne!(func.name.0.len(), 0);
    Ok(args[0].clone().map_many(
        move |columns| cross_product_column(&columns[0], &columns[1]),
        &[args[1].clone()],
        |_, fields| {
            Ok(Field::new(
                fields[0].name().clone(),
                DataType::List(Box::new(DataType::Float64)),
            ))
        },
    ))
}
