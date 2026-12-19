// Pure LIST_REDUCE, LIST_TRANSFORM, LIST_FILTER, and list-product lambda translation helpers.

fn list_product_int_column(lists: &ListChunked, name: PlSmallStr) -> PolarsResult<Column> {
    let mut int_rows: Vec<Option<i64>> = Vec::with_capacity(lists.len());
    for list_opt in lists.amortized_iter() {
        let Some(row) = list_opt else {
            int_rows.push(None);
            continue;
        };
        let mut prod: i64 = 1;
        let mut is_valid = true;
        for val in row.as_ref().iter() {
            if val.is_null() {
                is_valid = false;
                break;
            }
            let Some(num) = any_integer(&val) else {
                return Err(PolarsError::ComputeError(
                    "LIST_REDUCE product needs numeric list values".into(),
                ));
            };
            prod = prod.checked_mul(num).ok_or_else(|| {
                PolarsError::ComputeError(
                    "LIST_REDUCE product overflowed the 64-bit integer range".into(),
                )
            })?;
        }
        int_rows.push(is_valid.then_some(prod));
    }
    debug_assert_eq!(int_rows.len(), lists.len());
    Ok(Int64Chunked::from_iter_options(name, int_rows.into_iter()).into_column())
}

fn list_product_float_column(lists: &ListChunked, name: PlSmallStr) -> PolarsResult<Column> {
    let mut float_rows: Vec<Option<f64>> = Vec::with_capacity(lists.len());
    for list_opt in lists.amortized_iter() {
        let Some(row) = list_opt else {
            float_rows.push(None);
            continue;
        };
        let mut prod: f64 = 1.0;
        let mut is_valid = true;
        for val in row.as_ref().iter() {
            if val.is_null() {
                is_valid = false;
                break;
            }
            let Some(num) = any_float(&val) else {
                return Err(PolarsError::ComputeError(
                    "LIST_REDUCE product needs numeric list values".into(),
                ));
            };
            prod *= num;
        }
        float_rows.push(is_valid.then_some(prod));
    }
    debug_assert_eq!(float_rows.len(), lists.len());
    Ok(Float64Chunked::from_iter_options(name, float_rows.into_iter()).into_column())
}

fn list_product_expr(list: Expr) -> Expr {
    list.map(
        |column| {
            let lists = column.list()?;
            let name = column.name().clone();
            if lists.inner_dtype().is_integer() {
                list_product_int_column(lists, name)
            } else {
                list_product_float_column(lists, name)
            }
        },
        |_, field| {
            let is_integer = matches!(field.dtype(), DataType::List(inner) if inner.is_integer());
            Ok(Field::new(
                field.name().clone(),
                if is_integer {
                    DataType::Int64
                } else {
                    DataType::Float64
                },
            ))
        },
    )
}

fn lambda_argument2(
    arg: Option<&sqlparser::ast::FunctionArg>,
) -> Option<((&str, &str), &sqlparser::ast::Expr)> {
    let sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
        sqlparser::ast::Expr::JsonAccess {
            left,
            operator: sqlparser::ast::JsonOperator::Arrow,
            right,
        },
    )) = arg?
    else {
        return None;
    };
    let sqlparser::ast::Expr::Tuple(params) = left.as_ref() else {
        return None;
    };
    let [sqlparser::ast::Expr::Identifier(first), sqlparser::ast::Expr::Identifier(second)] =
        params.as_slice()
    else {
        return None;
    };
    debug_assert_eq!(params.len(), 2);
    debug_assert_ne!(first.value.len(), 0);
    Some((
        (first.value.as_str(), second.value.as_str()),
        right.as_ref(),
    ))
}

fn parse_list_reducer_body(
    name: &str,
    left_param: &str,
    right_param: &str,
    body: &sqlparser::ast::Expr,
) -> Result<ListReducer> {
    debug_assert_ne!(name.len(), 0);
    debug_assert_ne!(left_param.len(), 0);
    let unsupported = || {
        ExpressionError::UnsupportedOperation(format!(
            "{name} supports reducers x + y, x - y, x * y, x / y, x % y, x // y, x || y, x & y, x | y, x << y, x >> y, LEAST(x, y) and GREATEST(x, y)"
        ))
    };
    let is_param = |expr: &sqlparser::ast::Expr| match expr {
        sqlparser::ast::Expr::Identifier(ident) => {
            ident.value.eq_ignore_ascii_case(left_param)
                || ident.value.eq_ignore_ascii_case(right_param)
        }
        _ => false,
    };
    if let sqlparser::ast::Expr::BinaryOp {
        left: lhs,
        op,
        right: rhs,
    } = body
    {
        if is_param(lhs) && is_param(rhs) {
            return match op {
                sqlparser::ast::BinaryOperator::Plus => Ok(ListReducer::Sum),
                sqlparser::ast::BinaryOperator::Multiply => Ok(ListReducer::Product),
                sqlparser::ast::BinaryOperator::Divide => Ok(ListReducer::Divide),
                sqlparser::ast::BinaryOperator::Modulo => Ok(ListReducer::Modulo),
                sqlparser::ast::BinaryOperator::StringConcat => Ok(ListReducer::Concat),
                sqlparser::ast::BinaryOperator::BitwiseAnd => Ok(ListReducer::BitAnd),
                sqlparser::ast::BinaryOperator::BitwiseOr => Ok(ListReducer::BitOr),
                sqlparser::ast::BinaryOperator::PGBitwiseShiftLeft => Ok(ListReducer::ShiftLeft),
                sqlparser::ast::BinaryOperator::PGBitwiseShiftRight => Ok(ListReducer::ShiftRight),
                sqlparser::ast::BinaryOperator::DuckIntegerDivide => Ok(ListReducer::IntegerDivide),
                sqlparser::ast::BinaryOperator::Minus
                    if matches!(lhs.as_ref(), sqlparser::ast::Expr::Identifier(ident) if ident.value.eq_ignore_ascii_case(left_param))
                        && matches!(rhs.as_ref(), sqlparser::ast::Expr::Identifier(ident) if ident.value.eq_ignore_ascii_case(right_param)) =>
                {
                    Ok(ListReducer::Minus)
                }
                _ => Err(unsupported()),
            };
        }
    }
    if let sqlparser::ast::Expr::Function(function) = body {
        let fn_name = function.name.to_string().to_uppercase();
        let is_valid = matches!(fn_name.as_str(), "LEAST" | "GREATEST")
            && matches!(
                function.args.as_slice(),
                [
                    sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(a)),
                    sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(b)),
                ] if is_param(a) && is_param(b)
            );
        if is_valid {
            return Ok(if fn_name == "LEAST" {
                ListReducer::Min
            } else {
                ListReducer::Max
            });
        }
    }
    Err(unsupported())
}
