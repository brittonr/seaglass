use polars::prelude::*;

type DateTimeUtc = chrono::DateTime<chrono::Utc>;
type ExpressionError = crate::error::ExpressionError;
type Regex = regex::Regex;
type Result<T> = crate::error::Result<T>;

include!("budget/model.rs");

/// Translate a sqlparser expression to a Polars expression.
///
/// Deterministic by default: time-dependent SQL functions such as
/// `CURRENT_DATE` and `CURRENT_TIMESTAMP` require `translate_at(...)`.
pub fn translate(expr: &sqlparser::ast::Expr) -> Result<Expr> {
    translate_with_limits(expr, TranslationLimits::default())
}

/// Translate a sqlparser expression with explicit translation budgets.
pub fn translate_with_limits(
    expr: &sqlparser::ast::Expr,
    limits: TranslationLimits,
) -> Result<Expr> {
    validate_translation_budget(expr, limits)?;
    translate_inner(expr, None)
}

/// Translate a sqlparser expression with an explicit wall-clock input.
pub fn translate_at(expr: &sqlparser::ast::Expr, now_utc: DateTimeUtc) -> Result<Expr> {
    translate_at_with_limits(expr, now_utc, TranslationLimits::default())
}

/// Translate a sqlparser expression with explicit wall-clock input and budgets.
pub fn translate_at_with_limits(
    expr: &sqlparser::ast::Expr,
    now_utc: DateTimeUtc,
    limits: TranslationLimits,
) -> Result<Expr> {
    validate_translation_budget(expr, limits)?;
    translate_inner(expr, Some(&now_utc))
}

fn validate_translation_budget(
    expr: &sqlparser::ast::Expr,
    limits: TranslationLimits,
) -> Result<()> {
    let mut visited = 0_u32;
    let mut walk = TranslationBudgetWalk {
        limits,
        visited: &mut visited,
    };
    walk.validate_expr(expr, 1)
}

struct TranslationBudgetWalk<'a> {
    limits: TranslationLimits,
    visited: &'a mut u32,
}

impl TranslationBudgetWalk<'_> {
    fn validate_expr(&mut self, expr: &sqlparser::ast::Expr, depth: u32) -> Result<()> {
        debug_assert!(self.limits.max_depth > 0);
        debug_assert!(self.limits.max_nodes > 0);
        self.validate_expr_step(expr, depth)?;
        debug_assert!(*self.visited <= self.limits.max_nodes);
        Ok(())
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::no_recursion,
            reason = "bounded SQL AST preflight rejects excessive depth before translation"
        )
    )]
    fn validate_expr_step(&mut self, expr: &sqlparser::ast::Expr, depth: u32) -> Result<()> {
        debug_assert!(depth > 0);
        debug_assert!(*self.visited <= self.limits.max_nodes);
        self.validate_node(depth)?;
        match expr {
            sqlparser::ast::Expr::Nested(inner)
            | sqlparser::ast::Expr::UnaryOp { expr: inner, .. }
            | sqlparser::ast::Expr::IsNull(inner)
            | sqlparser::ast::Expr::IsNotNull(inner)
            | sqlparser::ast::Expr::IsFalse(inner)
            | sqlparser::ast::Expr::IsTrue(inner) => {
                self.validate_expr(inner, depth.saturating_add(1))
            }
            sqlparser::ast::Expr::BinaryOp { left, right, .. } => {
                self.validate_children(depth, &[left, right])
            }
            sqlparser::ast::Expr::Between {
                expr, low, high, ..
            } => self.validate_children(depth, &[expr, low, high]),
            sqlparser::ast::Expr::Ceil { expr, .. } | sqlparser::ast::Expr::Floor { expr, .. } => {
                self.validate_expr(expr, depth.saturating_add(1))
            }
            sqlparser::ast::Expr::InList { expr, list, .. } => {
                self.validate_in_list(expr, list, depth)
            }
            sqlparser::ast::Expr::Substring {
                expr,
                substring_from,
                substring_for,
                ..
            } => self.validate_substring(expr, substring_from, substring_for, depth),
            sqlparser::ast::Expr::Trim {
                expr,
                trim_what,
                trim_characters,
                ..
            } => self.validate_trim(expr, trim_what, trim_characters, depth),
            sqlparser::ast::Expr::Like { expr, pattern, .. }
            | sqlparser::ast::Expr::RLike { expr, pattern, .. }
            | sqlparser::ast::Expr::SimilarTo { expr, pattern, .. } => {
                self.validate_children(depth, &[expr, pattern])
            }
            sqlparser::ast::Expr::Case {
                operand,
                conditions,
                results,
                else_result,
            } => self.validate_case(operand, conditions, results, else_result, depth),
            sqlparser::ast::Expr::Function(func) => self.validate_function(func, depth),
            sqlparser::ast::Expr::Cast { expr, .. } => {
                self.validate_expr(expr, depth.saturating_add(1))
            }
            sqlparser::ast::Expr::Identifier(_)
            | sqlparser::ast::Expr::CompoundIdentifier(_)
            | sqlparser::ast::Expr::Value(_) => Ok(()),
            _ => Ok(()),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "node validation mutates the explicit visit budget and constructs typed errors"
        )
    )]
    fn validate_node(&mut self, depth: u32) -> Result<()> {
        if depth > self.limits.max_depth {
            return Err(ExpressionError::RecursionDepthExceeded(
                self.limits.max_depth,
            ));
        }
        *self.visited = self.visited.saturating_add(1);
        if *self.visited > self.limits.max_nodes {
            return Err(ExpressionError::TooManyItems {
                item_type: "SQL expression nodes".to_string(),
                count: *self.visited,
                max: self.limits.max_nodes,
            });
        }
        Ok(())
    }

    fn validate_children(&mut self, depth: u32, children: &[&sqlparser::ast::Expr]) -> Result<()> {
        let child_depth = depth.saturating_add(1);
        for child in children {
            self.validate_expr(child, child_depth)?;
        }
        Ok(())
    }

    fn validate_in_list(
        &mut self,
        expr: &sqlparser::ast::Expr,
        list: &[sqlparser::ast::Expr],
        depth: u32,
    ) -> Result<()> {
        debug_assert!(self.limits.max_in_list_items > 0);
        debug_assert!(*self.visited <= self.limits.max_nodes);
        let count = u32::try_from(list.len()).map_err(|_| ExpressionError::TooManyItems {
            item_type: "SQL IN-list items".to_string(),
            count: self.limits.max_in_list_items.saturating_add(1),
            max: self.limits.max_in_list_items,
        })?;
        if count > self.limits.max_in_list_items {
            return Err(ExpressionError::TooManyItems {
                item_type: "SQL IN-list items".to_string(),
                count,
                max: self.limits.max_in_list_items,
            });
        }
        self.validate_expr(expr, depth.saturating_add(1))?;
        self.validate_expr_slice(list, depth.saturating_add(1))
    }

    fn validate_substring(
        &mut self,
        expr: &sqlparser::ast::Expr,
        substring_from: &Option<Box<sqlparser::ast::Expr>>,
        substring_for: &Option<Box<sqlparser::ast::Expr>>,
        depth: u32,
    ) -> Result<()> {
        let child_depth = depth.saturating_add(1);
        self.validate_expr(expr, child_depth)?;
        if let Some(substring_from) = substring_from {
            self.validate_expr(substring_from, child_depth)?;
        }
        if let Some(substring_for) = substring_for {
            self.validate_expr(substring_for, child_depth)?;
        }
        Ok(())
    }

    fn validate_trim(
        &mut self,
        expr: &sqlparser::ast::Expr,
        trim_what: &Option<Box<sqlparser::ast::Expr>>,
        trim_characters: &Option<Vec<sqlparser::ast::Expr>>,
        depth: u32,
    ) -> Result<()> {
        let child_depth = depth.saturating_add(1);
        self.validate_expr(expr, child_depth)?;
        if let Some(trim_what) = trim_what {
            self.validate_expr(trim_what, child_depth)?;
        }
        if let Some(trim_characters) = trim_characters {
            self.validate_expr_slice(trim_characters, child_depth)?;
        }
        Ok(())
    }

    fn validate_case(
        &mut self,
        operand: &Option<Box<sqlparser::ast::Expr>>,
        conditions: &[sqlparser::ast::Expr],
        results: &[sqlparser::ast::Expr],
        else_result: &Option<Box<sqlparser::ast::Expr>>,
        depth: u32,
    ) -> Result<()> {
        let child_depth = depth.saturating_add(1);
        if let Some(operand) = operand {
            self.validate_expr(operand, child_depth)?;
        }
        self.validate_expr_slice(conditions, child_depth)?;
        self.validate_expr_slice(results, child_depth)?;
        if let Some(else_result) = else_result {
            self.validate_expr(else_result, child_depth)?;
        }
        Ok(())
    }

    fn validate_function(&mut self, func: &sqlparser::ast::Function, depth: u32) -> Result<()> {
        let child_depth = depth.saturating_add(1);
        for arg in &func.args {
            self.validate_function_arg(arg, child_depth)?;
        }
        Ok(())
    }

    fn validate_expr_slice(
        &mut self,
        expressions: &[sqlparser::ast::Expr],
        depth: u32,
    ) -> Result<()> {
        for expression in expressions {
            self.validate_expr(expression, depth)?;
        }
        Ok(())
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "function argument validation mutates the explicit visit budget"
        )
    )]
    fn validate_function_arg(
        &mut self,
        arg: &sqlparser::ast::FunctionArg,
        depth: u32,
    ) -> Result<()> {
        match arg {
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))
            | sqlparser::ast::FunctionArg::Named {
                arg: sqlparser::ast::FunctionArgExpr::Expr(expr),
                ..
            } => self.validate_expr(expr, depth),
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Wildcard) => {
                self.validate_node(depth)
            }
            _ => Ok(()),
        }
    }
}
