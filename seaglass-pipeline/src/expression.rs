//! Expression utilities for transformations

use polars::prelude::*;
use seaglass_types::errors::SchemaError;
use seaglass_types::pipeline::transformation::{OutputMode, Transformation};

/// Apply output mode to determine the column name
pub fn apply_output_mode(
    base_expr: Expr,
    transformation: &Transformation,
) -> Result<Expr, SchemaError> {
    let output_expr = match &transformation.output_mode {
        OutputMode::Replace => {
            // Replace the original column
            base_expr.alias(&transformation.column)
        }
        OutputMode::NewColumn => {
            // Create a new column with the default naming convention
            let new_name = format!("{}_{}", transformation.column, transformation.type_name);
            base_expr.alias(&new_name)
        }
        OutputMode::CustomColumn(custom_name) => {
            // Create a new column with a custom name
            base_expr.alias(custom_name)
        }
    };
    Ok(output_expr)
}

/// Convert a transformation to a Polars expression.
pub fn transformation_to_expr(transformation: &Transformation) -> Result<Expr, SchemaError> {
    // Use the transformation registry system
    let base_expr =
        crate::transformation_bridge::execute_transformation_expr_in_shell(transformation)?;
    apply_output_mode(base_expr, transformation)
}

/// Utilities for working with expressions
pub mod utils {
    use super::*;

    #[derive(Debug, Clone, Copy)]
    pub struct StringContainsArgs<'a> {
        pub column_name: &'a str,
        pub needle: &'a str,
        pub is_regex: bool,
    }

    #[derive(Debug, Clone, Copy)]
    pub struct StringAffixArgs<'a> {
        pub column_name: &'a str,
        pub affix: &'a str,
    }

    #[derive(Debug, Clone, Copy)]
    pub struct StringReplaceArgs<'a> {
        pub column_name: &'a str,
        pub from_text: &'a str,
        pub to_text: &'a str,
    }

    #[derive(Debug, Clone, Copy)]
    pub struct RegexReplaceArgs<'a> {
        pub column_name: &'a str,
        pub pattern_text: &'a str,
        pub replacement_text: &'a str,
    }

    #[derive(Debug, Clone, Copy)]
    pub struct MathOperationArgs<'a> {
        pub column_name: &'a str,
        pub operation_name: &'a str,
        pub operand: f64,
    }

    #[derive(Debug, Clone, Copy)]
    pub struct MathFunctionArgs<'a> {
        pub column_name: &'a str,
        pub function_name: &'a str,
    }

    #[derive(Debug, Clone, Copy)]
    pub struct DateTimeOperationArgs<'a> {
        pub column_name: &'a str,
        pub operation_name: &'a str,
        pub offset_days: Option<i64>,
    }

    #[derive(Debug, Clone, Copy)]
    pub struct TypeConversionArgs<'a> {
        pub column_name: &'a str,
        pub target_type_name: &'a str,
    }

    #[derive(Debug, Clone, Copy)]
    pub struct AggregationOperationArgs<'a> {
        pub column_name: &'a str,
        pub operation_name: &'a str,
    }

    /// Check if an expression is a simple column reference
    pub fn is_column_reference(expr: &Expr) -> bool {
        matches!(expr, Expr::Column(_))
    }

    /// Extract column name from a column reference expression
    pub fn extract_column_name(expr: &Expr) -> Option<String> {
        match expr {
            Expr::Column(name) => Some(name.to_string()),
            _ => None,
        }
    }

    /// Create a column reference expression
    pub fn column_ref(name: &str) -> Expr {
        col(name)
    }

    /// Create a literal expression
    pub fn literal(value: &str) -> Expr {
        lit(value)
    }

    /// Create a numeric literal expression
    pub fn numeric_literal(value: f64) -> Expr {
        lit(value)
    }

    /// Create a boolean literal expression
    pub fn boolean_literal(value: bool) -> Expr {
        lit(value)
    }

    /// Create a null literal expression
    pub fn null_literal() -> Expr {
        lit(NULL)
    }

    /// Combine multiple expressions with AND
    pub fn and_expressions(expressions: Vec<Expr>) -> Option<Expr> {
        expressions.into_iter().reduce(|acc, expr| acc.and(expr))
    }

    /// Combine multiple expressions with OR
    pub fn or_expressions(expressions: Vec<Expr>) -> Option<Expr> {
        expressions.into_iter().reduce(|acc, expr| acc.or(expr))
    }

    /// Create a case-when expression
    pub fn case_when(condition: Expr, then_expr: Expr, else_expr: Option<Expr>) -> Expr {
        let case = when(condition).then(then_expr);
        if let Some(else_val) = else_expr {
            case.otherwise(else_val)
        } else {
            case.otherwise(null_literal())
        }
    }

    /// Create an expression for string contains
    pub fn string_contains(args: StringContainsArgs<'_>) -> Expr {
        debug_assert!(!args.column_name.is_empty(), "column name cannot be empty");
        debug_assert!(!args.needle.is_empty(), "contains needle cannot be empty");
        col(args.column_name)
            .str()
            .contains(lit(args.needle), args.is_regex)
    }

    /// Create an expression for string starts with
    pub fn string_starts_with(args: StringAffixArgs<'_>) -> Expr {
        debug_assert!(!args.column_name.is_empty(), "column name cannot be empty");
        debug_assert!(!args.affix.is_empty(), "prefix cannot be empty");
        col(args.column_name).str().starts_with(lit(args.affix))
    }

    /// Create an expression for string ends with
    pub fn string_ends_with(args: StringAffixArgs<'_>) -> Expr {
        debug_assert!(!args.column_name.is_empty(), "column name cannot be empty");
        debug_assert!(!args.affix.is_empty(), "suffix cannot be empty");
        col(args.column_name).str().ends_with(lit(args.affix))
    }

    /// Create an expression for string replacement
    pub fn string_replace(args: StringReplaceArgs<'_>) -> Expr {
        debug_assert!(!args.column_name.is_empty(), "column name cannot be empty");
        debug_assert!(
            !args.from_text.is_empty(),
            "replacement source cannot be empty"
        );
        col(args.column_name)
            .str()
            .replace(lit(args.from_text), lit(args.to_text), false)
    }

    /// Create an expression for regex replacement
    pub fn regex_replace(args: RegexReplaceArgs<'_>) -> Expr {
        debug_assert!(!args.column_name.is_empty(), "column name cannot be empty");
        debug_assert!(
            !args.pattern_text.is_empty(),
            "regex pattern cannot be empty"
        );
        col(args.column_name).str().replace(
            lit(args.pattern_text),
            lit(args.replacement_text),
            true,
        )
    }

    /// Create an expression for string trimming
    pub fn string_trim(column: &str) -> Expr {
        // strip_chars with None means strip whitespace
        col(column).str().strip_chars(lit(Null {}))
    }

    /// Create an expression for string upper case
    pub fn string_upper_case(column: &str) -> Expr {
        col(column).str().to_uppercase()
    }

    /// Create an expression for string lower case
    pub fn string_lower_case(column: &str) -> Expr {
        col(column).str().to_lowercase()
    }

    /// Create an expression for string length
    pub fn string_length(column: &str) -> Expr {
        col(column).str().len_chars()
    }

    /// Create an expression for substring
    pub fn substring(column: &str, start: i64, length: Option<u64>) -> Expr {
        if let Some(len) = length {
            col(column).str().slice(lit(start), lit(len))
        } else {
            // Use a very large number to mean "to the end"
            col(column).str().slice(lit(start), lit(u64::MAX))
        }
    }

    /// Create an expression for mathematical operations
    pub fn math_operation(args: MathOperationArgs<'_>) -> Result<Expr, SchemaError> {
        debug_assert!(!args.column_name.is_empty(), "column name cannot be empty");
        debug_assert!(!args.operation_name.is_empty(), "operation cannot be empty");
        let col_expr = col(args.column_name);
        let value_expr = lit(args.operand);

        match args.operation_name {
            "add" => Ok(col_expr + value_expr),
            "subtract" => Ok(col_expr - value_expr),
            "multiply" => Ok(col_expr * value_expr),
            "divide" => Ok(col_expr / value_expr),
            "power" => Ok(col_expr.pow(value_expr)),
            "modulo" => Ok(col_expr % value_expr),
            _ => Err(SchemaError::InvalidParameterValue {
                parameter: "operation".to_string(),
                value: args.operation_name.to_string(),
                reason: "Unsupported math operation".to_string(),
            }),
        }
    }

    /// Create an expression for mathematical functions
    ///
    /// Note: Math functions are available through the transformation registry
    /// (e.g., "Round", "Abs", "Floor", "Ceil", "Sqrt"). This expression builder
    /// is kept simple - use the registry for full math function support.
    pub fn math_function(args: MathFunctionArgs<'_>) -> Result<Expr, SchemaError> {
        debug_assert!(!args.column_name.is_empty(), "column name cannot be empty");
        debug_assert!(
            !args.function_name.is_empty(),
            "function name cannot be empty"
        );
        // The Polars API requires using map() with closures for math functions.
        // These are properly implemented in the transformation registry.
        // This utility function is kept disabled to avoid duplicating complex logic.

        Err(SchemaError::InvalidParameterValue {
            parameter: "function".to_string(),
            value: args.function_name.to_string(),
            reason: format!(
                "Math function '{}' should be used via transformation registry (e.g., 'Round', 'Abs', 'Floor'). \
                Use crate::transformation_bridge::execute_transformation_expr() instead.",
                args.function_name
            ),
        })
    }

    /// Create an expression for date/time operations
    pub fn datetime_operation(args: DateTimeOperationArgs<'_>) -> Result<Expr, SchemaError> {
        debug_assert!(!args.column_name.is_empty(), "column name cannot be empty");
        debug_assert!(!args.operation_name.is_empty(), "operation cannot be empty");
        let col_expr = col(args.column_name).dt();

        match args.operation_name {
            "year" => Ok(col_expr.year()),
            "month" => Ok(col_expr.month()),
            "day" => Ok(col_expr.day()),
            "hour" => Ok(col_expr.hour()),
            "minute" => Ok(col_expr.minute()),
            "second" => Ok(col_expr.second()),
            "weekday" => Ok(col_expr.weekday()),
            "quarter" => Ok(col_expr.quarter()),
            "add_days" => {
                if let Some(_days) = args.offset_days {
                    // offset_by might have been renamed or removed in newer polars versions
                    // For now, return an error
                    Err(SchemaError::InvalidParameterValue {
                        parameter: "operation".to_string(),
                        value: args.operation_name.to_string(),
                        reason: "Date offset operations temporarily disabled - polars API change"
                            .to_string(),
                    })
                } else {
                    Err(SchemaError::MissingParameter {
                        transformation: "datetime_operation".to_string(),
                        parameter: "value".to_string(),
                    })
                }
            }
            "subtract_days" => {
                if let Some(_days) = args.offset_days {
                    // offset_by might have been renamed or removed in newer polars versions
                    // For now, return an error
                    Err(SchemaError::InvalidParameterValue {
                        parameter: "operation".to_string(),
                        value: args.operation_name.to_string(),
                        reason: "Date offset operations temporarily disabled - polars API change"
                            .to_string(),
                    })
                } else {
                    Err(SchemaError::MissingParameter {
                        transformation: "datetime_operation".to_string(),
                        parameter: "value".to_string(),
                    })
                }
            }
            _ => Err(SchemaError::InvalidParameterValue {
                parameter: "operation".to_string(),
                value: args.operation_name.to_string(),
                reason: "Unsupported datetime operation".to_string(),
            }),
        }
    }

    fn strict_temporal_parse_options() -> StrptimeOptions {
        StrptimeOptions {
            format: None,
            strict: true,
            exact: true,
            cache: true,
        }
    }

    fn parse_datetime_expr(expr: Expr) -> Expr {
        expr.cast(DataType::String).str().to_datetime(
            Some(TimeUnit::Milliseconds),
            None,
            strict_temporal_parse_options(),
            lit("raise"),
        )
    }

    /// Create an expression for type conversions
    pub fn type_conversion(args: TypeConversionArgs<'_>) -> Result<Expr, SchemaError> {
        debug_assert!(!args.column_name.is_empty(), "column name cannot be empty");
        debug_assert!(
            !args.target_type_name.is_empty(),
            "target type cannot be empty"
        );
        let col_expr = col(args.column_name);

        match args.target_type_name {
            "int" | "integer" => Ok(col_expr.cast(DataType::Int64)),
            "float" | "double" => Ok(col_expr.cast(DataType::Float64)),
            "string" | "str" => Ok(col_expr.cast(DataType::String)),
            "bool" | "boolean" => Ok(col_expr.cast(DataType::Boolean)),
            "date" => Ok(col_expr
                .cast(DataType::String)
                .str()
                .to_date(strict_temporal_parse_options())),
            "datetime" => Ok(parse_datetime_expr(col_expr)),
            "time" => Ok(col_expr.cast(DataType::Time)),
            _ => Err(SchemaError::InvalidParameterValue {
                parameter: "target_type".to_string(),
                value: args.target_type_name.to_string(),
                reason: "Unsupported target type".to_string(),
            }),
        }
    }

    /// Create an expression for aggregation operations
    pub fn aggregation_operation(args: AggregationOperationArgs<'_>) -> Result<Expr, SchemaError> {
        debug_assert!(!args.column_name.is_empty(), "column name cannot be empty");
        debug_assert!(!args.operation_name.is_empty(), "operation cannot be empty");
        let col_expr = col(args.column_name);

        match args.operation_name {
            "count" => Ok(col_expr.count()),
            "sum" => Ok(col_expr.sum()),
            "mean" | "avg" => Ok(col_expr.mean()),
            "median" => Ok(col_expr.median()),
            "min" => Ok(col_expr.min()),
            "max" => Ok(col_expr.max()),
            "std" => Ok(col_expr.std(1)),
            "var" => Ok(col_expr.var(1)),
            "first" => Ok(col_expr.first()),
            "last" => Ok(col_expr.last()),
            "unique" => Ok(col_expr.n_unique()),
            _ => Err(SchemaError::InvalidParameterValue {
                parameter: "operation".to_string(),
                value: args.operation_name.to_string(),
                reason: "Unsupported aggregation operation".to_string(),
            }),
        }
    }

    /// Validate that an expression is safe to execute
    pub fn validate_expression(expr: &Expr) -> Result<(), SchemaError> {
        // Basic validation - could be expanded
        match expr {
            Expr::Column(name) => {
                if name.is_empty() {
                    return Err(SchemaError::InvalidParameterValue {
                        parameter: "column".to_string(),
                        value: name.to_string(),
                        reason: "Column name cannot be empty".to_string(),
                    });
                }
            }
            Expr::Literal(_value) => {
                // Basic literal validation
                // LiteralValue is different from AnyValue in newer polars versions
                // For now, we'll skip validation of literals
            }
            _ => {
                // For other expression types, we assume they're valid
                // More specific validation could be added here
            }
        }
        Ok(())
    }
}
