//! Functional core: adapter for expression-based pipeline transformations.

use polars::prelude::*;

type ParameterMap = std::collections::HashMap<String, String>;

/// Metadata for expression-based transformations
#[derive(Debug, Clone)]
pub struct TransformationMetadata {
    pub name: String,
    pub description: String,
    pub category: String,
    pub input_columns: Vec<String>,
    pub output_type: OutputType,
}

#[derive(Debug, Clone)]
pub enum OutputType {
    Replace,
    NewColumn(String),
    MultiColumn(Vec<String>),
}

/// Arguments passed to transformation execution
pub struct TransformationArgs<'a> {
    pub dataframe: &'a DataFrame,
    pub column: Option<&'a str>,
    pub parameters: ParameterMap,
}

/// Adapter for using expressions as transformations
pub struct TransformationAdapter;

impl TransformationAdapter {
    pub fn new() -> Self {
        Self
    }

    /// Parse an expression string into ParsedExpr
    fn parse_expression(
        &self,
        expression: &str,
    ) -> crate::error::Result<crate::engine::ParsedExpr> {
        let normalized = crate::engine::normalizer::normalize(expression);
        crate::engine::sqlparser_bridge::parse_expression(&normalized)
    }

    /// Create a transformation from an expression string
    pub fn create_transformation(
        &self,
        name: String,
        expression: &str,
        output_column: Option<String>,
    ) -> crate::error::Result<ExpressionTransformation> {
        let parsed = self.parse_expression(expression)?;
        let input_columns = parsed.extract_columns();

        let output_type = match output_column {
            Some(col) => OutputType::NewColumn(col),
            None => OutputType::Replace,
        };

        Ok(ExpressionTransformation {
            expression: parsed,
            metadata: TransformationMetadata {
                name,
                description: format!("Expression: {expression}"),
                category: "Expression".to_string(),
                input_columns,
                output_type,
            },
        })
    }

    /// Execute an expression transformation.
    pub fn execute(
        &self,
        transformation: &ExpressionTransformation,
        args: &TransformationArgs,
    ) -> crate::error::Result<Expr> {
        self.execute_at(transformation, args, None)
    }

    /// Execute an expression transformation with an explicit timestamp input.
    pub fn execute_with_timestamp(
        &self,
        transformation: &ExpressionTransformation,
        args: &TransformationArgs,
        now_utc: chrono::DateTime<chrono::Utc>,
    ) -> crate::error::Result<Expr> {
        self.execute_at(transformation, args, Some(now_utc))
    }

    fn execute_at(
        &self,
        transformation: &ExpressionTransformation,
        args: &TransformationArgs,
        now_utc: Option<chrono::DateTime<chrono::Utc>>,
    ) -> crate::error::Result<Expr> {
        let polars_expr = match now_utc {
            Some(now_utc) => crate::engine::polars_translator::translate_at(
                transformation.expression.as_sqlparser_expr(),
                now_utc,
            )?,
            None => crate::engine::polars_translator::translate(
                transformation.expression.as_sqlparser_expr(),
            )?,
        };

        // If a specific column is provided, use it as context
        if let Some(_column) = args.column {
            // For expressions that don't reference columns, apply to the specified column
            if transformation.metadata.input_columns.is_empty() {
                // The expression will handle column references internally
                // No need to modify the expression here
            }
        }

        Ok(polars_expr)
    }
}

/// Expression-based transformation
pub struct ExpressionTransformation {
    pub expression: crate::engine::ParsedExpr,
    pub metadata: TransformationMetadata,
}

impl ExpressionTransformation {
    /// Get transformation metadata
    pub fn metadata(&self) -> &TransformationMetadata {
        &self.metadata
    }

    /// Convert to Polars expression.
    pub fn to_polars_expr(&self) -> crate::error::Result<Expr> {
        crate::engine::polars_translator::translate(self.expression.as_sqlparser_expr())
    }

    /// Convert to Polars expression with an explicit timestamp input.
    pub fn to_polars_expr_at(
        &self,
        now_utc: chrono::DateTime<chrono::Utc>,
    ) -> crate::error::Result<Expr> {
        crate::engine::polars_translator::translate_at(self.expression.as_sqlparser_expr(), now_utc)
    }

    /// Get required input columns
    pub fn input_columns(&self) -> &[String] {
        &self.metadata.input_columns
    }

    /// Get output type
    pub fn output_type(&self) -> &OutputType {
        &self.metadata.output_type
    }
}

impl Default for TransformationAdapter {
    fn default() -> Self {
        Self::new()
    }
}
