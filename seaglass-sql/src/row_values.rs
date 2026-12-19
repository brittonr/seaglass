//! Row-value comparisons, shared by the Polars translator and the in-memory
//! validation evaluator.

/// Expand a row-value comparison `(a, b) op (c, d)` into scalar comparisons.
/// `=` / `<>` compare every pair null-safely (`IS NOT DISTINCT FROM`), and the
/// ordering operators compare lexicographically with DuckDB's field order:
/// NULL equals NULL and sorts after every non-NULL value, so `(1, NULL) > (1, 2)`.
pub(crate) fn row_value_comparison(
    left: &sqlparser::ast::Expr,
    op: &sqlparser::ast::BinaryOperator,
    right: &sqlparser::ast::Expr,
) -> crate::error::Result<Option<sqlparser::ast::Expr>> {
    use sqlparser::ast::{BinaryOperator as Op, Expr as E};
    let (E::Tuple(lefts), E::Tuple(rights)) = (left, right) else {
        return Ok(None);
    };
    if lefts.len() != rights.len() || lefts.is_empty() {
        return Err(crate::error::ExpressionError::UnsupportedOperation(format!(
            "row values compared with {op} must have the same number of fields, got {} and {}",
            lefts.len(),
            rights.len()
        )));
    }
    let binary = |left: &E, op: Op, right: &E| E::BinaryOp { left: Box::new(left.clone()), op, right: Box::new(right.clone()) };
    let combine = |items: Vec<E>, op: Op| items.into_iter().reduce(|a, b| E::BinaryOp { left: Box::new(a), op: op.clone(), right: Box::new(b) });
    let pairs = || lefts.iter().zip(rights.iter());
    let is_null = |value: &E| E::IsNull(Box::new(value.clone()));
    let tied = |left: &E, right: &E| E::IsNotDistinctFrom(Box::new(left.clone()), Box::new(right.clone()));
    // A field comparison with DuckDB ordering: NULL equals NULL and sorts after
    // every non-NULL value. The all-NULL case is listed first because both
    // single-NULL branches would otherwise match it.
    let ordered_pair = |left: &E, right: &E, both: bool, left_null: bool, right_null: bool, op: Op| E::Case {
        operand: None,
        conditions: vec![
            binary(&is_null(left), Op::And, &is_null(right)),
            is_null(left),
            is_null(right),
        ],
        results: vec![
            E::Value(sqlparser::ast::Value::Boolean(both)),
            E::Value(sqlparser::ast::Value::Boolean(left_null)),
            E::Value(sqlparser::ast::Value::Boolean(right_null)),
        ],
        else_result: Some(Box::new(binary(left, op, right))),
    };
    let less_pair = |left: &E, right: &E, or_equal: bool| {
        ordered_pair(left, right, or_equal, false, true, if or_equal { Op::LtEq } else { Op::Lt })
    };
    let greater_pair = |left: &E, right: &E, or_equal: bool| {
        ordered_pair(left, right, or_equal, true, false, if or_equal { Op::GtEq } else { Op::Gt })
    };
    let expanded = match op {
        Op::Eq => combine(pairs().map(|(l, r)| tied(l, r)).collect(), Op::And),
        Op::NotEq => Some(E::UnaryOp {
            op: sqlparser::ast::UnaryOperator::Not,
            expr: Box::new(combine(pairs().map(|(l, r)| tied(l, r)).collect(), Op::And).expect("row fields are non-empty")),
        }),
        Op::Lt | Op::LtEq | Op::Gt | Op::GtEq => {
            let or_equal = matches!(op, Op::LtEq | Op::GtEq);
            let ascending = matches!(op, Op::Lt | Op::LtEq);
            let mut expr: Option<E> = None;
            for (index, (l, r)) in pairs().enumerate().rev() {
                let last = index + 1 == lefts.len();
                expr = Some(match (expr, last) {
                    (None, _) => if ascending {
                        less_pair(l, r, or_equal)
                    } else {
                        greater_pair(l, r, or_equal)
                    },
                    (Some(rest), false) => {
                        let strict = if ascending { less_pair(l, r, false) } else { greater_pair(l, r, false) };
                        E::Nested(Box::new(E::BinaryOp {
                            left: Box::new(strict),
                            op: Op::Or,
                            right: Box::new(E::Nested(Box::new(E::BinaryOp {
                                left: Box::new(tied(l, r)),
                                op: Op::And,
                                right: Box::new(rest),
                            }))),
                        }))
                    }
                    (Some(_), true) => unreachable!("the last field is built first"),
                });
            }
            expr
        }
        _ => {
            return Err(crate::error::ExpressionError::UnsupportedOperation(format!(
                "row values support =, <>, <, <=, >, and >=, not {op}"
            )))
        }
    };
    Ok(expanded)
}
