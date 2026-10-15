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
        | sqlparser::ast::Expr::IsNotNull(_) => {
            collect_columns_operations(expr, columns);
        }

        // Comparison expressions
        sqlparser::ast::Expr::Between { .. }
        | sqlparser::ast::Expr::Like { .. }
        | sqlparser::ast::Expr::SimilarTo { .. }
        | sqlparser::ast::Expr::InList { .. } => {
            collect_columns_comparisons(expr, columns);
        }

        // Complex expressions
        sqlparser::ast::Expr::Case { .. } | sqlparser::ast::Expr::Function(_) => {
            collect_columns_complex(expr, columns);
        }

        // Literals, wildcards, subqueries — no columns to extract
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

/// Collect columns from operation expressions (binary, unary, nested, null checks)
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
        sqlparser::ast::Expr::IsNull(inner) | sqlparser::ast::Expr::IsNotNull(inner) => {
            collect_columns(inner, columns);
        }
        _ => {} // Should not happen given the match above
    }
}

/// Collect columns from comparison expressions (between, like, in)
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
        _ => {} // Should not happen given the match above
    }
}

/// Collect columns from complex expressions (case, functions)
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
        sqlparser::ast::Expr::Function(func) => {
            collect_columns_function(func, columns);
        }
        _ => {} // Should not happen given the match above
    }
}

/// Collect columns from function expressions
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
    // Also check FILTER (WHERE ...) clause
    if let Some(filter) = &func.filter {
        collect_columns(filter, columns);
    }
}
