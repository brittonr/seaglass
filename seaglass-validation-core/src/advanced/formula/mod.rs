//! Functional core: pure expression evaluation against validation table facts.

mod dispatch;
mod operators;
#[cfg(test)]
mod tests;

/// Tiger Style: fixed recursion bound for user-authored validation expressions.
pub const MAX_VALIDATION_EXPRESSION_DEPTH: u32 = 64;

const FUNCTION_COUNT: &str = "count";
const FUNCTION_SUM: &str = "sum";
const FUNCTION_AVG: &str = "avg";
const FUNCTION_MEAN: &str = "mean";
const FUNCTION_MAX: &str = "max";
const FUNCTION_MIN: &str = "min";
const FUNCTION_IS_NOT_NULL: &str = "is_not_null";
const FUNCTION_NULL_RATE: &str = "null_rate";

struct BinaryInput<'a> {
    left: &'a crate::definitions::ValidationExpression,
    operator: &'a str,
    right: &'a crate::definitions::ValidationExpression,
}

/// Expression evaluator for custom validation rules
pub struct ExpressionEvaluator;

impl ExpressionEvaluator {
    /// Evaluate a validation expression against a backend-neutral table port.
    pub fn evaluate_with_table<T: crate::tabularfacts::ValidationTable + ?Sized>(
        expr: &crate::definitions::ValidationExpression,
        table: &T,
        context: &std::collections::HashMap<String, crate::definitions::ValidationValue>,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        Self::evaluate_at_depth(expr, table, context, 0)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new validation values must fail compilation until conditional truth semantics are defined"
        )
    )]
    pub(super) fn evaluate_at_depth<T: crate::tabularfacts::ValidationTable + ?Sized>(
        expr: &crate::definitions::ValidationExpression,
        table: &T,
        context: &std::collections::HashMap<String, crate::definitions::ValidationValue>,
        depth: u32,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        if depth > MAX_VALIDATION_EXPRESSION_DEPTH {
            return Err(
                crate::definitions::AdvancedValidationError::ExpressionDepthExceeded(
                    MAX_VALIDATION_EXPRESSION_DEPTH,
                ),
            );
        }

        let next_depth = Self::next_depth(depth)?;

        match expr {
            crate::definitions::ValidationExpression::Literal(value) => Ok(value.clone()),

            crate::definitions::ValidationExpression::Column(name) => {
                if let Some(value) = context.get(name) {
                    Ok(value.clone())
                } else if table.has_column(name)? {
                    Err(crate::definitions::AdvancedValidationError::RuleExecution(
                        format!(
                            "Column reference '{name}' is only supported as a function argument; use aggregate functions such as min({name}), max({name}), sum({name}), avg({name}), is_not_null({name}), or null_rate({name})"
                        ),
                    ))
                } else {
                    Err(crate::definitions::AdvancedValidationError::DataAccess(
                        format!("Column {name} not found"),
                    ))
                }
            }

            crate::definitions::ValidationExpression::Function { name, args } => {
                Self::evaluate_function(name, args, table, next_depth)
            }

            crate::definitions::ValidationExpression::BinaryOp {
                left,
                operator,
                right,
            } => Self::evaluate_binary_op(
                BinaryInput {
                    left,
                    operator: operator.as_str(),
                    right,
                },
                table,
                context,
                next_depth,
            ),

            crate::definitions::ValidationExpression::UnaryOp { operator, operand } => {
                Self::evaluate_unary_op(operator, operand, table, context, next_depth)
            }

            crate::definitions::ValidationExpression::Conditional {
                condition,
                if_true,
                if_false,
            } => {
                let cond_result = Self::evaluate_at_depth(condition, table, context, next_depth)?;
                match cond_result {
                    crate::definitions::ValidationValue::Boolean(true) => {
                        Self::evaluate_at_depth(if_true, table, context, next_depth)
                    }
                    crate::definitions::ValidationValue::Boolean(false) => {
                        Self::evaluate_at_depth(if_false, table, context, next_depth)
                    }
                    crate::definitions::ValidationValue::String(_)
                    | crate::definitions::ValidationValue::Integer(_)
                    | crate::definitions::ValidationValue::Float(_)
                    | crate::definitions::ValidationValue::Null => {
                        Err(crate::definitions::AdvancedValidationError::RuleExecution(
                            "Conditional expression must evaluate to boolean".to_string(),
                        ))
                    }
                }
            }
        }
    }

    fn next_depth(depth: u32) -> Result<u32, crate::definitions::AdvancedValidationError> {
        depth.checked_add(1).ok_or(
            crate::definitions::AdvancedValidationError::ExpressionDepthExceeded(
                MAX_VALIDATION_EXPRESSION_DEPTH,
            ),
        )
    }

    /// Evaluate a function by name after pure semantic planning.
    fn evaluate_function<T: crate::tabularfacts::ValidationTable + ?Sized>(
        name: &str,
        args: &[crate::definitions::ValidationExpression],
        table: &T,
        depth: u32,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        debug_assert!(depth <= MAX_VALIDATION_EXPRESSION_DEPTH.saturating_add(1));

        let plan = dispatch::TableFunctionPlan::from_call(name, args)?;
        Self::evaluate_table_function(plan, table)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new table function plans must fail compilation until their backend-neutral execution is defined"
        )
    )]
    fn evaluate_table_function<T: crate::tabularfacts::ValidationTable + ?Sized>(
        plan: dispatch::TableFunctionPlan<'_>,
        table: &T,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        match plan {
            dispatch::TableFunctionPlan::Count => Self::evaluate_count(table),
            dispatch::TableFunctionPlan::Aggregate {
                column_name,
                aggregate,
            } => Self::evaluate_aggregate(column_name, table, aggregate),
            dispatch::TableFunctionPlan::IsNotNull { column_name } => {
                Self::evaluate_is_not_null(column_name, table)
            }
            dispatch::TableFunctionPlan::NullRate { column_name } => {
                Self::evaluate_null_rate(column_name, table)
            }
        }
    }

    fn evaluate_count<T: crate::tabularfacts::ValidationTable + ?Sized>(
        table: &T,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        let row_count = table.row_count()?;
        i64::try_from(row_count)
            .map(crate::definitions::ValidationValue::Integer)
            .map_err(|error| {
                crate::definitions::AdvancedValidationError::DataAccess(format!(
                    "Row count overflow: {error}"
                ))
            })
    }

    fn evaluate_aggregate<T: crate::tabularfacts::ValidationTable + ?Sized>(
        column_name: &str,
        table: &T,
        aggregate: crate::tabularfacts::ValidationAggregate,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        table.aggregate(column_name, aggregate)
    }

    /// Evaluate is_not_null() function
    fn evaluate_is_not_null<T: crate::tabularfacts::ValidationTable + ?Sized>(
        column_name: &str,
        table: &T,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        Ok(crate::definitions::ValidationValue::Boolean(
            table.null_count(column_name)? == 0,
        ))
    }

    /// Evaluate null_rate() function
    fn evaluate_null_rate<T: crate::tabularfacts::ValidationTable + ?Sized>(
        column_name: &str,
        table: &T,
    ) -> Result<crate::definitions::ValidationValue, crate::definitions::AdvancedValidationError>
    {
        let null_count = table.null_count(column_name)?;
        let total_count = table.row_count()?;
        let facts = crate::tabularfacts::NullRateFacts {
            null_count,
            total_count,
        };
        Ok(crate::definitions::ValidationValue::Float(
            crate::tabularfacts::null_rate_from_facts(facts)?,
        ))
    }
}
