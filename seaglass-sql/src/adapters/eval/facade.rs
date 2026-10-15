pub struct ValidationAdapter;

impl ValidationAdapter {
    pub fn new() -> Self {
        Self
    }

    /// Parse an expression string into a cached ParsedExpr (RT-6).
    fn parse_expression(&self, expression: &str) -> Result<std::sync::Arc<ParsedExpr>> {
        let normalized = crate::engine::normalizer::normalize(expression);
        cache::cached_parse(normalized)
    }

    /// Evaluate a validation expression against row data
    pub fn evaluate_expression(
        &self,
        expression: &str,
        row_data: &HashMap<String, AdapterValue>,
    ) -> Result<AdapterValue> {
        debug_assert!(
            !expression.trim().is_empty(),
            "expression should not be empty"
        );
        debug_assert!(
            expression.len() <= 10000,
            "expression should not be excessively long"
        );

        let parsed = self.parse_expression(expression)?;
        ValidationEvaluator::evaluate(parsed.as_sqlparser_expr(), row_data)
    }

    /// Evaluate a validation expression with context for aggregates and window functions
    ///
    /// # Arguments
    /// * `expression` - The expression string to evaluate
    /// * `row_data` - Column values for the current row
    /// * `context` - Context containing pre-computed aggregate and window values
    ///
    /// # Example
    /// ```ignore
    /// let mut ctx = ValidationContext::new();
    /// ctx.set_aggregate("AVG(salary)", AdapterValue::Float(75000.0));
    /// ctx.set_current_row(0);
    ///
    /// let adapter = ValidationAdapter::new();
    /// let result = adapter.evaluate_expression_with_context(
    ///     "salary > AVG(salary)",
    ///     &row_data,
    ///     &ctx
    /// )?;
    /// ```
    pub fn evaluate_expression_with_context(
        &self,
        expression: &str,
        row_data: &HashMap<String, AdapterValue>,
        context: &ValidationContext,
    ) -> Result<AdapterValue> {
        debug_assert!(
            !expression.trim().is_empty(),
            "expression should not be empty"
        );
        debug_assert!(
            context
                .aggregate_values
                .len()
                .saturating_add(context.window_values.len())
                <= MAX_PRECOMPUTED_CONTEXT_VALUES,
            "context should not have excessive number of precomputed values"
        );

        let parsed = self.parse_expression(expression)?;
        ValidationEvaluator::evaluate_with_context(
            parsed.as_sqlparser_expr(),
            row_data,
            Some(context),
        )
    }

    /// Check if a validation expression passes (returns true)
    pub fn validate_row(
        &self,
        expression: &str,
        row_data: &HashMap<String, AdapterValue>,
    ) -> Result<bool> {
        debug_assert!(
            !expression.trim().is_empty(),
            "validation expression should not be empty"
        );
        debug_assert!(
            row_data.len() <= 1000,
            "row data should not have excessive columns"
        );

        let result = self.evaluate_expression(expression, row_data)?;
        require_boolean(result)
    }

    /// Validate a row with context for aggregates and window functions
    pub fn validate_row_with_context(
        &self,
        expression: &str,
        row_data: &HashMap<String, AdapterValue>,
        context: &ValidationContext,
    ) -> Result<bool> {
        debug_assert!(
            !expression.trim().is_empty(),
            "validation expression should not be empty"
        );
        debug_assert!(
            context.current_row_index < 10_000_000,
            "current row index should be reasonable"
        );

        let result = self.evaluate_expression_with_context(expression, row_data, context)?;
        require_boolean(result)
    }

    /// Create a validation rule from an expression
    pub fn create_rule(&self, name: String, expression: &str) -> Result<ValidationRule> {
        let parsed = self.parse_expression(expression)?;
        let mut columns = parsed.extract_columns();
        columns.sort();
        columns.dedup();

        Ok(ValidationRule {
            name,
            expression: expression.to_string(),
            ast: (*parsed).clone(),
            required_columns: columns,
        })
    }
}

impl Default for ValidationAdapter {
    fn default() -> Self {
        Self::new()
    }
}

/// A validation rule
pub struct ValidationRule {
    pub name: String,
    pub expression: String,
    pub ast: ParsedExpr,
    pub required_columns: Vec<String>,
}

impl ValidationRule {
    /// Validate a row against this rule
    pub fn validate(&self, row_data: &HashMap<String, AdapterValue>) -> Result<bool> {
        let result = ValidationEvaluator::evaluate(self.ast.as_sqlparser_expr(), row_data)?;
        require_boolean(result)
    }

    /// Validate a row with context for aggregates and window functions
    pub fn validate_with_context(
        &self,
        row_data: &HashMap<String, AdapterValue>,
        context: &ValidationContext,
    ) -> Result<bool> {
        let result = ValidationEvaluator::evaluate_with_context(
            self.ast.as_sqlparser_expr(),
            row_data,
            Some(context),
        )?;
        require_boolean(result)
    }
}
