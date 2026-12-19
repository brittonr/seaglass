// Pure LIST_REDUCE bitwise, binary division/modulo, and product column kernels.

/// Column name standing in for a lambda's parameter while its body is translated.
const LAMBDA_ELEMENT_MARKER: &str = "__seaglass_lambda_element";

#[derive(Clone, Copy)]
enum ListReducer {
    Sum,
    Minus,
    Product,
    Divide,
    Modulo,
    Concat,
    Min,
    Max,
    BitAnd,
    BitOr,
    ShiftLeft,
    ShiftRight,
    IntegerDivide,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BinaryReducer {
    Divide,
    Modulo,
    IntegerDivide,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BitwiseReducer {
    And,
    Or,
    Xor,
    ShiftLeft,
    ShiftRight,
}

fn list_reduce_bitwise_expr(list: Expr, initial: Option<Expr>, reducer: BitwiseReducer) -> Expr {
    match initial {
        Some(init_expr) => list.map_many(
            move |columns| list_reduce_bitwise_column(&columns[0], Some(&columns[1]), reducer),
            &[init_expr],
            |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::Int64)),
        ),
        None => list.map(
            move |column| list_reduce_bitwise_column(&column, None, reducer),
            |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
        ),
    }
}

fn step_bitwise_reduce(current: i64, operand: i64, reducer: BitwiseReducer) -> PolarsResult<i64> {
    if reducer == BitwiseReducer::And {
        return Ok(current & operand);
    }
    if reducer == BitwiseReducer::Or {
        return Ok(current | operand);
    }
    if reducer == BitwiseReducer::Xor {
        return Ok(current ^ operand);
    }
    debug_assert!(matches!(
        reducer,
        BitwiseReducer::ShiftLeft | BitwiseReducer::ShiftRight
    ));
    let shift_bits = u32::try_from(operand).map_err(|_| {
        PolarsError::ComputeError("LIST_REDUCE shift count must be between 0 and 63".into())
    })?;
    debug_assert_eq!(i64::from(shift_bits), operand);
    let shifted = if reducer == BitwiseReducer::ShiftLeft {
        current.checked_shl(shift_bits)
    } else {
        current.checked_shr(shift_bits)
    };
    shifted.ok_or_else(|| {
        PolarsError::ComputeError("LIST_REDUCE shift count must be between 0 and 63".into())
    })
}

fn list_reduce_bitwise_row(
    values: &Series,
    init_val: Option<i64>,
    reducer: BitwiseReducer,
) -> PolarsResult<Option<i64>> {
    let mut accumulator = init_val;
    let has_initial = init_val.is_some();
    for (pos_idx, value) in values.iter().enumerate() {
        if value.is_null() {
            return Ok(None);
        }
        let Some(operand) = any_integer(&value) else {
            return Err(PolarsError::ComputeError(
                "LIST_REDUCE bitwise reducers need integer values".into(),
            ));
        };
        if pos_idx == 0 && !has_initial {
            accumulator = Some(operand);
            continue;
        }
        let Some(current) = accumulator else {
            return Ok(None);
        };
        accumulator = Some(step_bitwise_reduce(current, operand, reducer)?);
    }
    debug_assert!(accumulator.is_some() || values.is_empty());
    debug_assert!(!has_initial || accumulator.is_some());
    Ok(accumulator)
}

fn list_reduce_bitwise_column(
    list: &Column,
    initial: Option<&Column>,
    reducer: BitwiseReducer,
) -> PolarsResult<Column> {
    let lists = list.list()?;
    let name = list.name().clone();
    let mut output = Vec::with_capacity(lists.len());
    for row_idx in 0..lists.len() {
        let Some(values) = lists.get_as_series(row_idx) else {
            output.push(None);
            continue;
        };
        let init_val = if let Some(init_col) = initial {
            let val = init_col.get(if init_col.len() == 1 { 0 } else { row_idx })?;
            if val.is_null() {
                output.push(None);
                continue;
            }
            let Some(num) = any_integer(&val) else {
                return Err(PolarsError::ComputeError(
                    "LIST_REDUCE bitwise reducers need integer values".into(),
                ));
            };
            Some(num)
        } else {
            None
        };
        output.push(list_reduce_bitwise_row(&values, init_val, reducer)?);
    }
    debug_assert_eq!(output.len(), lists.len());
    Ok(Series::new(name, output).into_column())
}
