// Uncorrelated expression subqueries.
//
// The expression translator works on one relation and has no access to other
// tables, so `x IN (SELECT ...)`, `EXISTS (SELECT ...)`, and a scalar
// `(SELECT ...)` are evaluated once while planning and replaced by literals:
// an IN list, TRUE/FALSE, or a single value. A subquery that refers to the
// outer row (a correlated subquery) fails while it is planned, because the
// outer columns are not in its scope.

/// Most values an `IN (SELECT ...)` subquery may return.
const MAX_SUBQUERY_IN_VALUES: usize = 10_000;

/// Replaces expression subqueries in one SELECT's clauses with their results.
struct SubqueryValues<'a> {
    tables: &'a TableMap,
    depth: u32,
    now_utc: Option<&'a DateTimeUtc>,
    error: Option<ExpressionError>,
}

impl SubqueryValues<'_> {
    fn collect(&self, subquery: &sqlparser::ast::Query) -> Result<DataFrame> {
        let planned = plan_query(subquery, self.tables, self.depth.saturating_add(1), self.now_utc)
            .map_err(|error| correlated_hint(subquery, error))?;
        planned
            .collect_in_memory()
            .map_err(|error| correlated_hint(subquery, statement_execution_error(subquery, error)))
    }

    fn replacement(&self, expr: &sqlparser::ast::Expr) -> Result<Option<sqlparser::ast::Expr>> {
        Ok(Some(match expr {
            sqlparser::ast::Expr::InSubquery { expr: operand, subquery, negated } => {
                let frame = self.collect(subquery)?;
                if frame.height() > MAX_SUBQUERY_IN_VALUES {
                    return Err(ExpressionError::UnsupportedOperation(format!(
                        "IN (SELECT ...) returned {} rows; at most {MAX_SUBQUERY_IN_VALUES} are supported, use a JOIN instead",
                        frame.height()
                    )));
                }
                let operand_width = match operand.as_ref() {
                    sqlparser::ast::Expr::Tuple(fields) => fields.len(),
                    _ => 1,
                };
                if frame.width() != operand_width {
                    return Err(ExpressionError::UnsupportedOperation(format!(
                        "IN (SELECT ...) compares {operand_width} value(s) with a subquery returning {} column(s): ({subquery})",
                        frame.width()
                    )));
                }
                if frame.width() == 1 {
                    let list = match frame.columns().first().map(Column::as_materialized_series) {
                        Some(series) => series
                            .iter()
                            .map(|value| any_value_literal(&value))
                            .collect::<Result<Vec<_>>>()?,
                        None => Vec::new(),
                    };
                    if list.is_empty() {
                        // `x IN ()` cannot be written in SQL text; with no rows IN is false
                        // and NOT IN is true, even for a NULL operand.
                        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Boolean(*negated))
                    } else {
                        sqlparser::ast::Expr::InList { expr: operand.clone(), list, negated: *negated }
                    }
                } else {
                    // Row-valued IN keeps SQL's three-valued equality: a NULL field makes
                    // the row comparison unknown. DuckDB returns true for a literal list
                    // with equal NULLs but NULL here, so do not use the literal row-IN
                    // rewrite (`IS NOT DISTINCT FROM`) for subquery rows.
                    let sqlparser::ast::Expr::Tuple(fields) = operand.as_ref() else {
                        return Err(ExpressionError::UnsupportedOperation(
                            "row IN (SELECT ...) needs a tuple on the left".to_string(),
                        ));
                    };
                    let mut rows = Vec::with_capacity(frame.height());
                    for row in 0..frame.height() {
                        let mut comparisons = Vec::with_capacity(frame.width());
                        for (field, column) in fields.iter().zip(frame.columns()) {
                            let value = column.get(row).map_err(query_execution_error)?;
                            comparisons.push(sqlparser::ast::Expr::BinaryOp {
                                left: Box::new(field.clone()),
                                op: sqlparser::ast::BinaryOperator::Eq,
                                right: Box::new(any_value_literal(&value)?),
                            });
                        }
                        rows.push(sqlparser::ast::Expr::Nested(Box::new(comparisons
                            .into_iter()
                            .reduce(|left, right| sqlparser::ast::Expr::BinaryOp {
                                left: Box::new(left),
                                op: sqlparser::ast::BinaryOperator::And,
                                right: Box::new(right),
                            })
                            .expect("row IN has at least one field"))));
                    }
                    if rows.is_empty() {
                        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Boolean(*negated))
                    } else {
                        let any = sqlparser::ast::Expr::Nested(Box::new(rows
                            .into_iter()
                            .reduce(|left, right| sqlparser::ast::Expr::BinaryOp {
                                left: Box::new(left),
                                op: sqlparser::ast::BinaryOperator::Or,
                                right: Box::new(right),
                            })
                            .expect("row list is non-empty")));
                        if *negated {
                            sqlparser::ast::Expr::UnaryOp {
                                op: sqlparser::ast::UnaryOperator::Not,
                                expr: Box::new(any),
                            }
                        } else {
                            any
                        }
                    }
                }
            }
            sqlparser::ast::Expr::Exists { subquery, negated } => {
                let planned =
                    plan_query(subquery, self.tables, self.depth.saturating_add(1), self.now_utc)
                        .map_err(|error| correlated_hint(subquery, error))?;
                let rows = planned
                    .limit(1)
                    .collect_in_memory()
                    .map_err(|error| statement_execution_error(subquery, error))?
                    .height();
                sqlparser::ast::Expr::Value(sqlparser::ast::Value::Boolean((rows > 0) != *negated))
            }
            sqlparser::ast::Expr::Subquery(subquery) => {
                let frame = self.collect(subquery)?;
                if frame.width() != 1 {
                    return Err(ExpressionError::UnsupportedOperation(format!(
                        "a subquery used as a value must return one column, got {}: ({subquery})",
                        frame.width()
                    )));
                }
                match frame.height() {
                    0 => sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null),
                    1 => {
                        let value = frame
                            .columns()
                            .first()
                            .map(|column| column.get(0))
                            .transpose()
                            .map_err(query_execution_error)?
                            .unwrap_or(AnyValue::Null);
                        any_value_literal(&value)?
                    }
                    rows => {
                        return Err(ExpressionError::UnsupportedOperation(format!(
                            "a scalar subquery returned {rows} rows; it must return at most one: ({subquery})"
                        )));
                    }
                }
            }
            _ => return Ok(None),
        }))
    }
}

impl sqlparser::ast::VisitorMut for SubqueryValues<'_> {
    type Break = ();

    fn pre_visit_expr(
        &mut self,
        expr: &mut sqlparser::ast::Expr,
    ) -> std::ops::ControlFlow<Self::Break> {
        match self.replacement(expr) {
            Ok(Some(replacement)) => *expr = replacement,
            Ok(None) => {}
            Err(error) => {
                self.error = Some(error);
                return std::ops::ControlFlow::Break(());
            }
        }
        std::ops::ControlFlow::Continue(())
    }
}

/// Point a failed subquery at the likely cause when it names a missing column.
fn correlated_hint(subquery: &sqlparser::ast::Query, error: ExpressionError) -> ExpressionError {
    let message = error.to_string();
    if message.contains("unable to find column") || message.contains("not found") {
        return ExpressionError::UnsupportedOperation(format!(
            "subquery ({subquery}) failed: {message}; correlated subqueries (that refer to the outer query's columns) are not supported, use a JOIN"
        ));
    }
    error
}

/// SQL literal for one subquery result value.
fn any_value_literal(value: &AnyValue<'_>) -> Result<sqlparser::ast::Expr> {
    let number = |text: String| sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, false));
    Ok(match value {
        AnyValue::Null => sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null),
        AnyValue::Boolean(flag) => sqlparser::ast::Expr::Value(sqlparser::ast::Value::Boolean(*flag)),
        AnyValue::Int8(v) => number(v.to_string()),
        AnyValue::Int16(v) => number(v.to_string()),
        AnyValue::Int32(v) => number(v.to_string()),
        AnyValue::Int64(v) => number(v.to_string()),
        AnyValue::UInt8(v) => number(v.to_string()),
        AnyValue::UInt16(v) => number(v.to_string()),
        AnyValue::UInt32(v) => number(v.to_string()),
        AnyValue::UInt64(v) => number(v.to_string()),
        AnyValue::Float32(v) if v.is_finite() => float_literal(f64::from(*v)),
        AnyValue::Float64(v) if v.is_finite() => float_literal(*v),
        AnyValue::String(text) => {
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString((*text).to_string()))
        }
        AnyValue::StringOwned(text) => {
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text.to_string()))
        }
        AnyValue::Date(days) => {
            let date = chrono::NaiveDate::from_ymd_opt(1970, 1, 1)
                .and_then(|epoch| epoch.checked_add_signed(chrono::Duration::days(i64::from(*days))))
                .ok_or_else(|| {
                    ExpressionError::EvaluationError(format!("subquery date {days} is out of range"))
                })?;
            sqlparser::ast::Expr::TypedString {
                data_type: sqlparser::ast::DataType::Date,
                value: date.format("%Y-%m-%d").to_string(),
            }
        }
        other => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "a subquery used as a value returned {}, which cannot be used here; supported: \
                 Boolean, integer, finite float, text, and DATE",
                other.dtype()
            )));
        }
    })
}

/// A float literal that reads back as the same `f64` and stays a float.
fn float_literal(value: f64) -> sqlparser::ast::Expr {
    let mut text = format!("{value:?}");
    if !text.contains(['.', 'e', 'E']) {
        text.push_str(".0");
    }
    sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, false))
}

/// Replace the expression subqueries in a SELECT's own clauses (not FROM).
fn substitute_subquery_values(
    select: &sqlparser::ast::Select,
    order_by: &[sqlparser::ast::OrderByExpr],
    tables: &TableMap,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Option<(sqlparser::ast::Select, Vec<sqlparser::ast::OrderByExpr>)>> {
    let mut found = false;
    {
        struct Finder<'f>(&'f mut bool);
        impl sqlparser::ast::Visitor for Finder<'_> {
            type Break = ();
            fn pre_visit_expr(&mut self, expr: &sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
                if matches!(
                    expr,
                    sqlparser::ast::Expr::InSubquery { .. }
                        | sqlparser::ast::Expr::Exists { .. }
                        | sqlparser::ast::Expr::Subquery(_)
                ) {
                    *self.0 = true;
                    return std::ops::ControlFlow::Break(());
                }
                std::ops::ControlFlow::Continue(())
            }
        }
        let mut finder = Finder(&mut found);
        let _ = sqlparser::ast::Visit::visit(&select.projection, &mut finder);
        let _ = sqlparser::ast::Visit::visit(&select.selection, &mut finder);
        let _ = sqlparser::ast::Visit::visit(&select.having, &mut finder);
        let _ = sqlparser::ast::Visit::visit(&select.qualify, &mut finder);
        for item in order_by {
            let _ = sqlparser::ast::Visit::visit(item, &mut finder);
        }
    }
    if !found {
        return Ok(None);
    }
    let mut select = select.clone();
    let mut order_by = order_by.to_vec();
    let mut values = SubqueryValues { tables, depth, now_utc, error: None };
    let _ = sqlparser::ast::VisitMut::visit(&mut select.projection, &mut values);
    let _ = sqlparser::ast::VisitMut::visit(&mut select.selection, &mut values);
    let _ = sqlparser::ast::VisitMut::visit(&mut select.having, &mut values);
    let _ = sqlparser::ast::VisitMut::visit(&mut select.qualify, &mut values);
    let _ = sqlparser::ast::VisitMut::visit(&mut order_by, &mut values);
    if let Some(error) = values.error {
        return Err(error);
    }
    Ok(Some((select, order_by)))
}
