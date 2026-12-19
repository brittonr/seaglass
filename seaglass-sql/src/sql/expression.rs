//! ParsedExpr — wrapper around sqlparser's AST expression node.
//!
//! # FCIS: Functional Core
//!
//! Pure data type with display formatting and column extraction.
//! No I/O, no side effects.

type ColumnList = Vec<String>;
type SqlExpr = sqlparser::ast::Expr;
type SqlFunction = sqlparser::ast::Function;

/// A parsed SQL expression backed by sqlparser's AST.
///
/// This wraps `sqlparser::ast::Expr` to provide a stable API boundary
/// between the engine internals and consumers. Consumers work with
/// `ParsedExpr` without depending on sqlparser types directly.
#[derive(Debug, Clone)]
pub struct ParsedExpr {
    inner: SqlExpr,
}

impl ParsedExpr {
    /// Create a new `ParsedExpr` from a sqlparser expression.
    pub fn new(expr: SqlExpr) -> Self {
        Self { inner: expr }
    }

    /// Access the underlying sqlparser expression.
    pub fn as_sqlparser_expr(&self) -> &SqlExpr {
        &self.inner
    }

    /// Consume self and return the underlying sqlparser expression.
    pub fn into_sqlparser_expr(self) -> SqlExpr {
        self.inner
    }

    /// Extract column names referenced in this expression.
    ///
    /// Walks the AST and collects all `Identifier` and `CompoundIdentifier`
    /// nodes. Returns column names in the order they appear.
    pub fn extract_columns(&self) -> Vec<String> {
        let mut columns = Vec::new();
        collect_columns(&self.inner, &mut columns);
        columns
    }
}

impl std::fmt::Display for ParsedExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.inner)
    }
}

/// Recursively walk a sqlparser expression and collect column identifiers.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "AST collection mutates a heap vector through non-const APIs"
    )
)]
fn collect_columns(expr: &SqlExpr, columns: &mut ColumnList) {
    match expr {
        // Simple identifier expressions
        sqlparser::ast::Expr::Identifier(_) | sqlparser::ast::Expr::CompoundIdentifier(_) => {
            collect_columns_identifiers(expr, columns);
        }

        // Operation expressions
        sqlparser::ast::Expr::BinaryOp { .. }
        | sqlparser::ast::Expr::UnaryOp { .. }
        | sqlparser::ast::Expr::Nested(_)
        | sqlparser::ast::Expr::IsNull(_)
        | sqlparser::ast::Expr::IsNotNull(_)
        | sqlparser::ast::Expr::IsTrue(_)
        | sqlparser::ast::Expr::IsNotTrue(_)
        | sqlparser::ast::Expr::IsFalse(_)
        | sqlparser::ast::Expr::IsNotFalse(_)
        | sqlparser::ast::Expr::IsUnknown(_)
        | sqlparser::ast::Expr::IsNotUnknown(_) => {
            collect_columns_operations(expr, columns);
        }

        // Comparison expressions
        sqlparser::ast::Expr::Between { .. }
        | sqlparser::ast::Expr::Like { .. }
        | sqlparser::ast::Expr::ILike { .. }
        | sqlparser::ast::Expr::SimilarTo { .. }
        | sqlparser::ast::Expr::InList { .. }
        | sqlparser::ast::Expr::IsDistinctFrom(_, _)
        | sqlparser::ast::Expr::IsNotDistinctFrom(_, _) => {
            collect_columns_comparisons(expr, columns);
        }

        // Complex expressions
        sqlparser::ast::Expr::Case { .. }
        | sqlparser::ast::Expr::Cast { .. }
        | sqlparser::ast::Expr::Function(_)
        | sqlparser::ast::Expr::ArrayAgg(_) => {
            collect_columns_complex(expr, columns);
        }

        // Parser-special scalar syntax: source operand first, then auxiliary operands.
        sqlparser::ast::Expr::TryCast { expr, .. }
        | sqlparser::ast::Expr::SafeCast { expr, .. }
        | sqlparser::ast::Expr::Extract { expr, .. }
        | sqlparser::ast::Expr::Ceil { expr, .. }
        | sqlparser::ast::Expr::Floor { expr, .. }
        | sqlparser::ast::Expr::Collate { expr, .. }
        | sqlparser::ast::Expr::AtTimeZone { timestamp: expr, .. } => collect_columns(expr, columns),
        sqlparser::ast::Expr::Position { expr, r#in } => {
            collect_columns(expr, columns);
            collect_columns(r#in, columns);
        }
        sqlparser::ast::Expr::Substring { expr, substring_from, substring_for, .. } => {
            collect_columns(expr, columns);
            for operand in [substring_from, substring_for].into_iter().flatten() {
                collect_columns(operand, columns);
            }
        }
        sqlparser::ast::Expr::Trim { expr, trim_what, trim_characters, .. } => {
            collect_columns(expr, columns);
            if let Some(what) = trim_what {
                collect_columns(what, columns);
            }
            for character in trim_characters.iter().flatten() {
                collect_columns(character, columns);
            }
        }
        sqlparser::ast::Expr::Overlay { expr, overlay_what, overlay_from, overlay_for } => {
            for operand in [expr, overlay_what, overlay_from] {
                collect_columns(operand, columns);
            }
            if let Some(length) = overlay_for {
                collect_columns(length, columns);
            }
        }

        // Containers, element access and quantified comparisons.
        sqlparser::ast::Expr::Tuple(items)
        | sqlparser::ast::Expr::Struct { values: items, .. }
        | sqlparser::ast::Expr::Array(sqlparser::ast::Array { elem: items, .. }) => {
            for item in items {
                collect_columns(item, columns);
            }
        }
        sqlparser::ast::Expr::ArrayIndex { obj: base, indexes: keys }
        | sqlparser::ast::Expr::MapAccess { column: base, keys } => {
            collect_columns(base, columns);
            for key in keys {
                collect_columns(key, columns);
            }
        }
        sqlparser::ast::Expr::JsonAccess { left, right, .. }
        | sqlparser::ast::Expr::AnyOp { left, right, .. }
        | sqlparser::ast::Expr::AllOp { left, right, .. }
        | sqlparser::ast::Expr::InUnnest { expr: left, array_expr: right, .. } => {
            collect_columns(left, columns);
            collect_columns(right, columns);
        }
        sqlparser::ast::Expr::CompositeAccess { expr, .. }
        | sqlparser::ast::Expr::Named { expr, .. } => collect_columns(expr, columns),

        // Other expression families, including literals and subqueries, are not traversed.
        _ => {}
    }
}

/// Collect column identifiers from simple identifier expressions
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "identifier collection clones strings into a heap vector"
    )
)]
fn collect_columns_identifiers(expr: &SqlExpr, columns: &mut ColumnList) {
    match expr {
        sqlparser::ast::Expr::Identifier(ident) => {
            columns.push(ident.value.clone());
        }
        sqlparser::ast::Expr::CompoundIdentifier(parts) => {
            // For "table.column", take the last part as the column name
            if let Some(last) = parts.last() {
                columns.push(last.value.clone());
            }
        }
        _ => {} // Should not happen given the match above
    }
}

/// Collect columns from operation expressions, including null/truth tests.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "operation traversal dispatches through the non-const recursive collector"
    )
)]
fn collect_columns_operations(expr: &SqlExpr, columns: &mut ColumnList) {
    match expr {
        sqlparser::ast::Expr::BinaryOp { left, right, .. } => {
            collect_columns(left, columns);
            collect_columns(right, columns);
        }
        sqlparser::ast::Expr::UnaryOp { expr, .. } => {
            collect_columns(expr, columns);
        }
        sqlparser::ast::Expr::Nested(inner) => {
            collect_columns(inner, columns);
        }
        sqlparser::ast::Expr::IsNull(inner)
        | sqlparser::ast::Expr::IsNotNull(inner)
        | sqlparser::ast::Expr::IsTrue(inner)
        | sqlparser::ast::Expr::IsNotTrue(inner)
        | sqlparser::ast::Expr::IsFalse(inner)
        | sqlparser::ast::Expr::IsNotFalse(inner)
        | sqlparser::ast::Expr::IsUnknown(inner)
        | sqlparser::ast::Expr::IsNotUnknown(inner) => {
            collect_columns(inner, columns);
        }
        _ => {} // Should not happen given the match above
    }
}

/// Collect columns from comparisons, including null-safe and pattern predicates.
fn collect_columns_comparisons(expr: &SqlExpr, columns: &mut ColumnList) {
    match expr {
        sqlparser::ast::Expr::Between {
            expr, low, high, ..
        } => {
            collect_columns(expr, columns);
            collect_columns(low, columns);
            collect_columns(high, columns);
        }
        sqlparser::ast::Expr::Like { expr, pattern, .. }
        | sqlparser::ast::Expr::ILike { expr, pattern, .. }
        | sqlparser::ast::Expr::SimilarTo { expr, pattern, .. } => {
            collect_columns(expr, columns);
            collect_columns(pattern, columns);
        }
        sqlparser::ast::Expr::InList { expr, list, .. } => {
            collect_columns(expr, columns);
            for item in list {
                collect_columns(item, columns);
            }
        }
        sqlparser::ast::Expr::IsDistinctFrom(left, right)
        | sqlparser::ast::Expr::IsNotDistinctFrom(left, right) => {
            collect_columns(left, columns);
            collect_columns(right, columns);
        }
        _ => {} // Should not happen given the match above
    }
}

/// Collect columns from complex expressions (case, casts, functions)
fn collect_columns_complex(expr: &SqlExpr, columns: &mut ColumnList) {
    match expr {
        sqlparser::ast::Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            if let Some(op) = operand {
                collect_columns(op, columns);
            }
            for cond in conditions {
                collect_columns(cond, columns);
            }
            for result in results {
                collect_columns(result, columns);
            }
            if let Some(el) = else_result {
                collect_columns(el, columns);
            }
        }
        sqlparser::ast::Expr::Cast { expr, .. } => {
            collect_columns(expr, columns);
        }
        sqlparser::ast::Expr::Function(func) => {
            collect_columns_function(func, columns);
        }
        sqlparser::ast::Expr::ArrayAgg(aggregate) => {
            collect_columns(&aggregate.expr, columns);
            if let Some(ordering) = &aggregate.order_by {
                for order in ordering {
                    collect_columns(&order.expr, columns);
                }
            }
            if let Some(limit) = &aggregate.limit {
                collect_columns(limit, columns);
            }
        }
        _ => {} // Should not happen given the match above
    }
}

/// Collect function arguments, aggregate ordering, filters and inline window keys.
fn collect_columns_function(func: &SqlFunction, columns: &mut ColumnList) {
    for arg in &func.args {
        match arg {
            sqlparser::ast::FunctionArg::Unnamed(arg_expr)
            | sqlparser::ast::FunctionArg::Named { arg: arg_expr, .. } => {
                if let sqlparser::ast::FunctionArgExpr::Expr(expr) = arg_expr {
                    collect_columns(expr, columns);
                }
                // FunctionArgExpr::Wildcard and QualifiedWildcard
                // have no column names to extract
            }
        }
    }
    for order in &func.order_by {
        collect_columns(&order.expr, columns);
    }
    // Also check FILTER (WHERE ...) clause
    if let Some(filter) = &func.filter {
        collect_columns(filter, columns);
    }
    if let Some(sqlparser::ast::WindowType::WindowSpec(window)) = &func.over {
        for partition in &window.partition_by {
            collect_columns(partition, columns);
        }
        for order in &window.order_by {
            collect_columns(&order.expr, columns);
        }
    }
}

/// `(a, b) IN ((1, 2), (3, 4))` as `(a = 1 AND b = 2) OR (a = 3 AND b = 4)`, which keeps
/// SQL's three-valued result. `None` when the operand is not a row; an error when a list
/// entry is not a row of the same width.
pub(super) fn row_in_list_comparisons(
    operand: &sqlparser::ast::Expr,
    list: &[sqlparser::ast::Expr],
    negated: bool,
) -> Option<Result<sqlparser::ast::Expr, String>> {
    use sqlparser::ast::{BinaryOperator, Expr, UnaryOperator};
    let Expr::Tuple(fields) = operand else { return None };
    let mut alternatives = Vec::with_capacity(list.len());
    for entry in list {
        let Expr::Tuple(values) = entry else {
            return Some(Err(format!("row IN needs rows of {} values in its list", fields.len())));
        };
        if values.len() != fields.len() {
            return Some(Err(format!(
                "row IN compares {} values with a row of {}",
                fields.len(),
                values.len()
            )));
        }
        let matches = fields
            .iter()
            .zip(values)
            .map(|(field, value)| Expr::IsNotDistinctFrom(
                Box::new(field.clone()),
                Box::new(value.clone()),
            ))
            .reduce(|left, right| Expr::BinaryOp { left: Box::new(left), op: BinaryOperator::And, right: Box::new(right) })?;
        alternatives.push(Expr::Nested(Box::new(matches)));
    }
    let any = alternatives
        .into_iter()
        .reduce(|left, right| Expr::BinaryOp { left: Box::new(left), op: BinaryOperator::Or, right: Box::new(right) })?;
    let any = Expr::Nested(Box::new(any));
    Some(Ok(if negated { Expr::UnaryOp { op: UnaryOperator::Not, expr: Box::new(any) } } else { any }))
}

/// `s LIKE ANY ('a%', 'b%')` / `s NOT ILIKE ALL (ARRAY['a%'])` as plain `LIKE` tests joined
/// by OR (ANY) or AND (ALL); as in PostgreSQL, `NOT` applies to each pattern. `None` for an
/// ordinary pattern.
pub(super) fn quantified_like(expr: &sqlparser::ast::Expr) -> Option<sqlparser::ast::Expr> {
    use sqlparser::ast::{BinaryOperator, Expr, FunctionArg, FunctionArgExpr};
    let (operand, negated, pattern, escape_char, case_insensitive) = match expr {
        Expr::Like { expr, negated, pattern, escape_char } => (expr, *negated, pattern, *escape_char, false),
        Expr::ILike { expr, negated, pattern, escape_char } => (expr, *negated, pattern, *escape_char, true),
        _ => return None,
    };
    let Expr::Function(function) = pattern.as_ref() else { return None };
    let quantifier = function.name.to_string().to_uppercase();
    let joiner = match quantifier.as_str() {
        "ANY" | "SOME" => BinaryOperator::Or,
        "ALL" => BinaryOperator::And,
        _ => return None,
    };
    let mut patterns = Vec::with_capacity(function.args.len());
    for argument in &function.args {
        let FunctionArg::Unnamed(FunctionArgExpr::Expr(pattern)) = argument else { return None };
        match pattern {
            Expr::Array(array) => patterns.extend(array.elem.iter().cloned()),
            other => patterns.push(other.clone()),
        }
    }
    let test = |pattern: Expr| {
        let (expr, pattern) = (operand.clone(), Box::new(pattern));
        if case_insensitive {
            Expr::ILike { expr, negated, pattern, escape_char }
        } else {
            Expr::Like { expr, negated, pattern, escape_char }
        }
    };
    let combined = patterns
        .into_iter()
        .map(test)
        .reduce(|left, right| Expr::BinaryOp { left: Box::new(left), op: joiner.clone(), right: Box::new(right) })?;
    Some(Expr::Nested(Box::new(combined)))
}
