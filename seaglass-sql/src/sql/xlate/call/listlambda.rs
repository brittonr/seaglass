// Pure LIST_REDUCE, LIST_TRANSFORM, and LIST_FILTER translation helpers.

fn translate_list_reduce(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if func.args.len() != 2 && func.args.len() != 3 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: name.to_string(),
            expected: 2,
            actual: func.args.len(),
        });
    }
    let Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(list_ast))) =
        func.args.first()
    else {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} takes a list and a lambda"
        )));
    };
    let Some(((left_param, right_param), body)) = lambda_argument2(func.args.get(1)) else {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} lambda must have the form (x, y) -> x + y"
        )));
    };
    let reducer = parse_list_reducer_body(name, left_param, right_param, body)?;
    let raw_list = translate_inner(list_ast, now_utc)?;
    let initial = match func.args.get(2) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))) => {
            Some(translate_inner(expr, now_utc)?)
        }
        None => None,
        Some(_) => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "{name} initial value must be an expression"
            )))
        }
    };
    let list = if initial.is_none() {
        raw_list.map(
            |column| {
                for row in column.list()?.amortized_iter().flatten() {
                    if row.as_ref().is_empty() {
                        return Err(PolarsError::ComputeError(
                            "Cannot perform list_reduce on an empty input list".into(),
                        ));
                    }
                }
                Ok(column)
            },
            |_, field| Ok(field.clone()),
        )
    } else {
        raw_list
    };
    debug_assert_ne!(name.len(), 0);
    build_list_reduce_expr(list, initial, reducer)
}

fn list_reduce_binary_kind(reducer: ListReducer) -> Option<BinaryReducer> {
    if matches!(reducer, ListReducer::Divide) {
        Some(BinaryReducer::Divide)
    } else if matches!(reducer, ListReducer::Modulo) {
        Some(BinaryReducer::Modulo)
    } else if matches!(reducer, ListReducer::IntegerDivide) {
        Some(BinaryReducer::IntegerDivide)
    } else {
        None
    }
}

fn list_reduce_bitwise_kind(reducer: ListReducer) -> Option<BitwiseReducer> {
    if matches!(reducer, ListReducer::BitAnd) {
        Some(BitwiseReducer::And)
    } else if matches!(reducer, ListReducer::BitOr) {
        Some(BitwiseReducer::Or)
    } else if matches!(reducer, ListReducer::ShiftLeft) {
        Some(BitwiseReducer::ShiftLeft)
    } else if matches!(reducer, ListReducer::ShiftRight) {
        Some(BitwiseReducer::ShiftRight)
    } else {
        None
    }
}

fn list_reduce_base_aggregate(list: &Expr, total: &Expr, reducer: ListReducer) -> Result<Expr> {
    debug_assert!(list_reduce_binary_kind(reducer).is_none());
    debug_assert!(list_reduce_bitwise_kind(reducer).is_none());
    if matches!(reducer, ListReducer::Sum) {
        return Ok(total.clone());
    }
    if matches!(reducer, ListReducer::Minus) {
        let first = list.clone().list().first();
        return Ok(first.clone() - (total.clone() - first));
    }
    if matches!(reducer, ListReducer::Product) {
        return Ok(list_product_expr(list.clone()));
    }
    if matches!(reducer, ListReducer::Concat) {
        let strings = list
            .clone()
            .list()
            .eval(polars_lazy::dsl::element().cast(DataType::String));
        return Ok(join_string_lists(strings, lit(""), true));
    }
    if matches!(reducer, ListReducer::Min) {
        return Ok(list.clone().list().min());
    }
    if matches!(reducer, ListReducer::Max) {
        return Ok(list.clone().list().max());
    }
    Err(ExpressionError::UnsupportedOperation(
        "LIST_REDUCE reducer handled separately".to_string(),
    ))
}

fn combine_list_reduce_initial(
    init_expr: &Expr,
    aggregate: Expr,
    total: Expr,
    reducer: ListReducer,
) -> Result<Expr> {
    debug_assert!(list_reduce_binary_kind(reducer).is_none());
    debug_assert!(list_reduce_bitwise_kind(reducer).is_none());
    if matches!(reducer, ListReducer::Sum) {
        return Ok(init_expr.clone() + aggregate);
    }
    if matches!(reducer, ListReducer::Minus) {
        return Ok(init_expr.clone() - total);
    }
    if matches!(reducer, ListReducer::Product) {
        return Ok(init_expr.clone() * aggregate);
    }
    if matches!(reducer, ListReducer::Concat) {
        return Ok(polars_lazy::dsl::concat_str(
            [init_expr.clone().cast(DataType::String), aggregate],
            "",
            false,
        ));
    }
    if matches!(reducer, ListReducer::Min) {
        return polars_lazy::dsl::min_horizontal([init_expr.clone(), aggregate])
            .map_err(|error| ExpressionError::EvaluationError(error.to_string()));
    }
    if matches!(reducer, ListReducer::Max) {
        return polars_lazy::dsl::max_horizontal([init_expr.clone(), aggregate])
            .map_err(|error| ExpressionError::EvaluationError(error.to_string()));
    }
    Err(ExpressionError::UnsupportedOperation(
        "LIST_REDUCE reducer handled separately".to_string(),
    ))
}

fn build_list_reduce_expr(list: Expr, initial: Option<Expr>, reducer: ListReducer) -> Result<Expr> {
    if let Some(bin_op) = list_reduce_binary_kind(reducer) {
        return Ok(list_reduce_binary_expr(list, initial, bin_op));
    }
    if let Some(bit_op) = list_reduce_bitwise_kind(reducer) {
        return Ok(list_reduce_bitwise_expr(list, initial, bit_op));
    }
    let has_null = list
        .clone()
        .list()
        .eval(polars_lazy::dsl::element().is_null().cast(DataType::Int64))
        .list()
        .sum()
        .cast(DataType::Int64)
        .gt(lit(0_i64));
    let is_empty_list = list.clone().list().len().eq(lit(0_i64));
    let total = list.clone().list().sum();
    let aggregate = list_reduce_base_aggregate(&list, &total, reducer)?;
    debug_assert!(list_reduce_binary_kind(reducer).is_none());
    debug_assert!(list_reduce_bitwise_kind(reducer).is_none());
    let Some(init_expr) = initial else {
        return Ok(when(has_null).then(lit(NULL)).otherwise(aggregate));
    };
    let combined = combine_list_reduce_initial(&init_expr, aggregate, total, reducer)?;
    let empty_value = if matches!(reducer, ListReducer::Concat) {
        init_expr.clone().cast(DataType::String)
    } else {
        init_expr.clone()
    };
    Ok(when(init_expr.is_null().or(has_null))
        .then(lit(NULL))
        .when(is_empty_list)
        .then(empty_value)
        .otherwise(combined))
}

fn lambda_argument(
    arg: Option<&sqlparser::ast::FunctionArg>,
) -> Option<(&str, &sqlparser::ast::Expr)> {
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
    let sqlparser::ast::Expr::Identifier(parameter) = left.as_ref() else {
        return None;
    };
    Some((parameter.value.as_str(), right.as_ref()))
}

/// DuckDB's `LIST_TRANSFORM` and `LIST_FILTER` translation.
fn translate_list_lambda(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Option<Expr>> {
    let name = func.name.to_string().to_uppercase();
    if matches!(name.as_str(), "LIST_REDUCE" | "ARRAY_REDUCE" | "REDUCE") {
        return translate_list_reduce(func, &name, now_utc).map(Some);
    }
    let is_filter = match name.as_str() {
        "LIST_TRANSFORM" | "LIST_APPLY" | "ARRAY_TRANSFORM" | "ARRAY_APPLY" | "APPLY" => false,
        "LIST_FILTER" | "ARRAY_FILTER" | "FILTER" => true,
        _ => return Ok(None),
    };
    let (
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(list_ast))),
        Some((parameter, body_ast)),
        2,
    ) = (
        func.args.first(),
        lambda_argument(func.args.get(1)),
        func.args.len(),
    )
    else {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} takes a list and a lambda such as x -> x * 2"
        )));
    };
    struct Rename<'p>(&'p str);
    impl sqlparser::ast::VisitorMut for Rename<'_> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if let sqlparser::ast::Expr::Identifier(ident) = expr {
                if ident.value.eq_ignore_ascii_case(self.0) {
                    *ident = sqlparser::ast::Ident::new(LAMBDA_ELEMENT_MARKER);
                }
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut body = body_ast.clone();
    let _flow = sqlparser::ast::VisitMut::visit(&mut body, &mut Rename(parameter));
    let translated = translate_inner(&body, now_utc)?;
    let mut outer_col: Option<String> = None;
    let per_element = translated.map_expr(|expr| match expr {
        Expr::Column(column) if column.as_str() == LAMBDA_ELEMENT_MARKER => Expr::Element,
        Expr::Column(column) => {
            outer_col.get_or_insert_with(|| column.to_string());
            Expr::Column(column)
        }
        other => other,
    });
    if let Some(column) = outer_col {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} lambda may read only its parameter '{parameter}', not column '{column}'"
        )));
    }
    let list = translate_inner(list_ast, now_utc)?;
    let evaluated = if is_filter {
        Expr::Element.filter(per_element)
    } else {
        per_element
    };
    debug_assert_ne!(parameter.len(), 0);
    Ok(Some(list.list().eval(evaluated)))
}
