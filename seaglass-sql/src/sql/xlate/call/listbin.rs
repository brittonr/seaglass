// Pure LIST_REDUCE binary division/modulo column kernels.

fn list_reduce_binary_expr(list: Expr, initial: Option<Expr>, reducer: BinaryReducer) -> Expr {
    match initial {
        Some(init_expr) => list.map_many(
            move |columns| list_reduce_binary_column(&columns[0], Some(&columns[1]), reducer),
            &[init_expr],
            |_, fields| {
                Ok(Field::new(
                    fields[0].name().clone(),
                    reduce_binary_dtype(fields[0].dtype(), Some(fields[1].dtype())),
                ))
            },
        ),
        None => list.map(
            move |column| list_reduce_binary_column(&column, None, reducer),
            |_, field| {
                Ok(Field::new(
                    field.name().clone(),
                    reduce_binary_dtype(field.dtype(), None),
                ))
            },
        ),
    }
}

fn reduce_binary_dtype(list: &DataType, initial: Option<&DataType>) -> DataType {
    let is_integer = matches!(list, DataType::List(inner) if inner.is_integer())
        && initial.is_none_or(DataType::is_integer);
    if is_integer {
        DataType::Int64
    } else {
        DataType::Float64
    }
}

fn step_binary_int_reduce(
    current: i64,
    divisor: i64,
    reducer: BinaryReducer,
) -> PolarsResult<Option<i64>> {
    if divisor == 0 {
        if reducer != BinaryReducer::Divide {
            return Ok(None);
        }
        return Err(PolarsError::ComputeError("Division by zero".into()));
    }
    debug_assert_ne!(divisor, 0);
    let next_opt = if reducer == BinaryReducer::Modulo {
        current.checked_rem(divisor)
    } else if reducer == BinaryReducer::IntegerDivide {
        current.checked_div(divisor)
    } else {
        let result = (current as f64 / divisor as f64).round_ties_even();
        if !result.is_finite() || result < i64::MIN as f64 || result > i64::MAX as f64 {
            None
        } else {
            Some(result as i64)
        }
    };
    let next_val = next_opt.ok_or_else(|| {
        PolarsError::ComputeError("LIST_REDUCE division overflowed the 64-bit integer range".into())
    })?;
    debug_assert!(next_opt.is_some());
    Ok(Some(next_val))
}

fn list_reduce_binary_int_row(
    values: &Series,
    init_val: Option<i64>,
    reducer: BinaryReducer,
) -> PolarsResult<Option<i64>> {
    let mut acc = init_val;
    let has_initial = init_val.is_some();
    for (pos_idx, val) in values.iter().enumerate() {
        if val.is_null() {
            return Ok(None);
        }
        let Some(num) = any_integer(&val) else {
            return Err(PolarsError::ComputeError(
                "LIST_REDUCE division needs numeric values".into(),
            ));
        };
        if pos_idx == 0 && !has_initial {
            acc = Some(num);
            continue;
        }
        let Some(current) = acc else {
            return Ok(None);
        };
        let Some(next_val) = step_binary_int_reduce(current, num, reducer)? else {
            return Ok(None);
        };
        acc = Some(next_val);
    }
    debug_assert!(acc.is_some() || values.is_empty());
    debug_assert!(!has_initial || acc.is_some());
    Ok(acc)
}

fn list_reduce_binary_float_row(
    values: &Series,
    init_val: Option<f64>,
    reducer: BinaryReducer,
) -> PolarsResult<Option<f64>> {
    let mut acc = init_val;
    let has_initial = init_val.is_some();
    for (pos_idx, val) in values.iter().enumerate() {
        if val.is_null() {
            return Ok(None);
        }
        let Some(num) = any_float(&val) else {
            return Err(PolarsError::ComputeError(
                "LIST_REDUCE division needs numeric values".into(),
            ));
        };
        if pos_idx == 0 && !has_initial {
            acc = Some(num);
            continue;
        }
        if num == 0.0 {
            if reducer == BinaryReducer::Modulo {
                return Ok(None);
            }
            return Err(PolarsError::ComputeError("Division by zero".into()));
        }
        let Some(current) = acc else {
            return Ok(None);
        };
        acc = Some(if reducer == BinaryReducer::Modulo {
            current % num
        } else {
            current / num
        });
    }
    debug_assert!(acc.is_some() || values.is_empty());
    debug_assert!(!has_initial || acc.is_some());
    Ok(acc)
}

fn list_reduce_binary_column(
    list: &Column,
    initial: Option<&Column>,
    reducer: BinaryReducer,
) -> PolarsResult<Column> {
    let lists = list.list()?;
    let is_integer =
        lists.inner_dtype().is_integer() && initial.is_none_or(|col| col.dtype().is_integer());
    if reducer == BinaryReducer::IntegerDivide && !is_integer {
        return Err(PolarsError::ComputeError(
            "LIST_REDUCE integer division needs integer values".into(),
        ));
    }
    let name = list.name().clone();
    if is_integer {
        let mut int_rows = Vec::with_capacity(lists.len());
        for row_idx in 0..lists.len() {
            let Some(values) = lists.get_as_series(row_idx) else {
                int_rows.push(None);
                continue;
            };
            let init_val = if let Some(init_col) = initial {
                let val = init_col.get(if init_col.len() == 1 { 0 } else { row_idx })?;
                if val.is_null() {
                    int_rows.push(None);
                    continue;
                }
                let Some(num) = any_integer(&val) else {
                    return Err(PolarsError::ComputeError(
                        "LIST_REDUCE division needs numeric values".into(),
                    ));
                };
                Some(num)
            } else {
                None
            };
            int_rows.push(list_reduce_binary_int_row(&values, init_val, reducer)?);
        }
        debug_assert_eq!(int_rows.len(), lists.len());
        return Ok(Int64Chunked::from_iter_options(name, int_rows.into_iter()).into_column());
    }
    let mut float_rows = Vec::with_capacity(lists.len());
    for row_idx in 0..lists.len() {
        let Some(values) = lists.get_as_series(row_idx) else {
            float_rows.push(None);
            continue;
        };
        let init_val = if let Some(init_col) = initial {
            let val = init_col.get(if init_col.len() == 1 { 0 } else { row_idx })?;
            if val.is_null() {
                float_rows.push(None);
                continue;
            }
            let Some(num) = any_float(&val) else {
                return Err(PolarsError::ComputeError(
                    "LIST_REDUCE division needs numeric values".into(),
                ));
            };
            Some(num)
        } else {
            None
        };
        float_rows.push(list_reduce_binary_float_row(&values, init_val, reducer)?);
    }
    debug_assert_eq!(float_rows.len(), lists.len());
    Ok(Float64Chunked::from_iter_options(name, float_rows.into_iter()).into_column())
}
