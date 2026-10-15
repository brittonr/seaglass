//! Function-call planning.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TableFunctionPlan<'a> {
    Count,
    Aggregate {
        column_name: &'a str,
        aggregate: crate::tabularfacts::ValidationAggregate,
    },
    IsNotNull {
        column_name: &'a str,
    },
    NullRate {
        column_name: &'a str,
    },
}

impl<'a> TableFunctionPlan<'a> {
    pub(super) fn from_call(
        name: &str,
        args: &'a [crate::definitions::ValidationExpression],
    ) -> Result<Self, crate::definitions::AdvancedValidationError> {
        if name.eq_ignore_ascii_case(super::FUNCTION_COUNT) {
            return Ok(Self::Count);
        }
        if name.eq_ignore_ascii_case(super::FUNCTION_SUM) {
            return Self::aggregate(
                args,
                crate::tabularfacts::ValidationAggregate::Sum,
                super::FUNCTION_SUM,
            );
        }
        if name.eq_ignore_ascii_case(super::FUNCTION_AVG)
            || name.eq_ignore_ascii_case(super::FUNCTION_MEAN)
        {
            return Self::aggregate(
                args,
                crate::tabularfacts::ValidationAggregate::Mean,
                super::FUNCTION_AVG,
            );
        }
        if name.eq_ignore_ascii_case(super::FUNCTION_MAX) {
            return Self::aggregate(
                args,
                crate::tabularfacts::ValidationAggregate::Max,
                super::FUNCTION_MAX,
            );
        }
        if name.eq_ignore_ascii_case(super::FUNCTION_MIN) {
            return Self::aggregate(
                args,
                crate::tabularfacts::ValidationAggregate::Min,
                super::FUNCTION_MIN,
            );
        }
        if name.eq_ignore_ascii_case(super::FUNCTION_IS_NOT_NULL) {
            return Ok(Self::IsNotNull {
                column_name: Self::extract_column_arg(args, super::FUNCTION_IS_NOT_NULL)?,
            });
        }
        if name.eq_ignore_ascii_case(super::FUNCTION_NULL_RATE) {
            return Ok(Self::NullRate {
                column_name: Self::extract_column_arg(args, super::FUNCTION_NULL_RATE)?,
            });
        }
        Err(crate::definitions::AdvancedValidationError::RuleExecution(
            format!("Unknown function: {name}"),
        ))
    }

    fn aggregate(
        args: &'a [crate::definitions::ValidationExpression],
        aggregate: crate::tabularfacts::ValidationAggregate,
        function_name: &str,
    ) -> Result<Self, crate::definitions::AdvancedValidationError> {
        Ok(Self::Aggregate {
            column_name: Self::extract_column_arg(args, function_name)?,
            aggregate,
        })
    }

    /// Extract column name from first argument, validating args.
    fn extract_column_arg(
        args: &'a [crate::definitions::ValidationExpression],
        function_name: &str,
    ) -> Result<&'a str, crate::definitions::AdvancedValidationError> {
        if args.is_empty() {
            return Err(crate::definitions::AdvancedValidationError::RuleExecution(
                format!("{function_name}() requires a column name"),
            ));
        }

        match &args[0] {
            crate::definitions::ValidationExpression::Column(col_name) => Ok(col_name.as_str()),
            _ => Err(crate::definitions::AdvancedValidationError::RuleExecution(
                format!("{function_name}() argument must be a column name"),
            )),
        }
    }
}
