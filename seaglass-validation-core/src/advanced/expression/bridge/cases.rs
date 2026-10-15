//! CASE expression conversion.

pub(super) fn convert_case(
    operand: &Option<Box<sqlparser::ast::Expr>>,
    conditions: &[sqlparser::ast::Expr],
    results: &[sqlparser::ast::Expr],
    else_result: &Option<Box<sqlparser::ast::Expr>>,
) -> crate::definitions::ValidationExpression {
    let has_paired_case_branches = conditions.len() == results.len();
    debug_assert!(
        has_paired_case_branches,
        "CASE conditions and results must pair one-to-one"
    );
    if let Some(case_expr) = operand {
        debug_assert!(
            super::has_non_empty_sql(case_expr.as_ref()),
            "CASE operand must render to SQL"
        );
    }
    debug_assert!(
        conditions.iter().all(super::has_non_empty_sql),
        "CASE conditions must render to SQL"
    );
    debug_assert!(
        results.iter().all(super::has_non_empty_sql),
        "CASE results must render to SQL"
    );
    if let Some(else_expr) = else_result {
        debug_assert!(
            super::has_non_empty_sql(else_expr.as_ref()),
            "CASE else result must render to SQL"
        );
    }

    if conditions.is_empty() {
        return else_result
            .as_ref()
            .map(|e| super::to_validation_expr_unchecked(e))
            .unwrap_or(crate::definitions::ValidationExpression::Literal(
                crate::definitions::ValidationValue::Null,
            ));
    }

    // For simple CASE (CASE x WHEN v1 THEN r1 ...), convert conditions to equality checks
    let conditions_iter: Vec<crate::definitions::ValidationExpression> =
        if let Some(case_expr) = operand {
            conditions
                .iter()
                .map(|cond| crate::definitions::ValidationExpression::BinaryOp {
                    left: Box::new(super::to_validation_expr_unchecked(case_expr)),
                    operator: "=".to_string(),
                    right: Box::new(super::to_validation_expr_unchecked(cond)),
                })
                .collect()
        } else {
            conditions
                .iter()
                .map(super::to_validation_expr_unchecked)
                .collect()
        };

    let results_iter: Vec<crate::definitions::ValidationExpression> = results
        .iter()
        .map(super::to_validation_expr_unchecked)
        .collect();

    // Build nested Conditional from back to front
    let base_else = else_result
        .as_ref()
        .map(|e| super::to_validation_expr_unchecked(e))
        .unwrap_or(crate::definitions::ValidationExpression::Literal(
            crate::definitions::ValidationValue::Null,
        ));

    conditions_iter.into_iter().zip(results_iter).rev().fold(
        base_else,
        |else_branch, (cond, result)| crate::definitions::ValidationExpression::Conditional {
            condition: Box::new(cond),
            if_true: Box::new(result),
            if_false: Box::new(else_branch),
        },
    )
}
