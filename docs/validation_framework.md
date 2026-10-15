# Validation Framework Documentation

## Overview

The Seaglass Validation Framework provides comprehensive data validation capabilities for pipeline data processing. It supports multiple validation types including custom expressions, data quality checks, cross-pipeline validation, schema validation, and business logic rules.

## Architecture

### Core Components

1. **Validation Engine** (`src/validation_framework/core/engine.rs`)
   - Central orchestrator for rule execution
   - Manages rule lifecycle and execution context
   - Provides rule suggestions based on data characteristics

2. **Expression Evaluator** (`src/services/advanced_validation/expression_evaluator.rs`)
   - Evaluates custom validation expressions against DataFrames
   - Supports functions: count(), sum(), avg(), max(), min(), is_not_null(), null_rate()
   - Handles boolean logic, comparisons, and conditional expressions

3. **Statistical Analyzer** (`src/services/advanced_validation/statistical.rs`)
   - Computes advanced statistical metrics
   - Detects outliers using z-score and IQR methods
   - Provides data distribution analysis

4. **Cross-Pipeline Validator** (`src/validation_framework/cross_pipeline/validator.rs`)
   - Compares data between different pipelines
   - Supports multiple comparison types:
     - Exact match
     - Numeric tolerance
     - Row count
     - Column sum/average
     - Set containment
     - Schema match

## Validation Rule Types

### 1. Custom Validation Rules
```rust
// Example: Check if age is between 18 and 100
ValidationExpression::BinaryOp {
    left: Box::new(ValidationExpression::BinaryOp {
        left: Box::new(ValidationExpression::Column("age".to_string())),
        operator: ">=".to_string(),
        right: Box::new(ValidationExpression::Literal(ValidationValue::Integer(18))),
    }),
    operator: "AND".to_string(),
    right: Box::new(ValidationExpression::BinaryOp {
        left: Box::new(ValidationExpression::Column("age".to_string())),
        operator: "<=".to_string(),
        right: Box::new(ValidationExpression::Literal(ValidationValue::Integer(100))),
    }),
}
```

### 2. Data Quality Rules
```rust
DataQualityRule {
    column: "email".to_string(),
    min_completeness: Some(0.95),  // 95% non-null
    max_null_rate: Some(0.05),      // Max 5% nulls
    pattern: Some(r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$".to_string()),
    statistical_bounds: Some(StatisticalBounds {
        z_score_threshold: Some(3.0),
        iqr_multiplier: Some(1.5),
        percentile_bounds: None,
    }),
    ..Default::default()
}
```

### 3. Cross-Pipeline Rules
```rust
CrossPipelineRule {
    source_pipeline: "etl_pipeline".to_string(),
    source_column: "customer_id".to_string(),
    target_pipeline: "validation_pipeline".to_string(),
    target_column: "cust_id".to_string(),
    validation_type: CrossPipelineValidationType::ExactMatch,
    tolerance: None,
}
```

## Expression Language

### Supported Functions
- `count()` - Returns the number of rows
- `sum(column)` - Sum of numeric column values
- `avg(column)` / `mean(column)` - Average of numeric column
- `max(column)` - Maximum value in column
- `min(column)` - Minimum value in column
- `is_not_null(column)` - True if column has no null values
- `null_rate(column)` - Percentage of null values (0.0-1.0)

### Operators
- Comparison: `=`, `!=`, `>`, `<`, `>=`, `<=`
- Logical: `AND`, `OR`, `NOT`
- Arithmetic: `+`, `-`, `*`, `/` (in expressions)

### Example Expressions
```
// Check completeness
null_rate(email) <= 0.05

// Validate numeric range
age >= 18 AND age <= 100

// Complex business rule
(status = 'ACTIVE' AND balance > 0) OR status = 'PENDING'

// Cross-column validation
end_date > start_date

// Aggregate validation
avg(price) > 10.0 AND max(price) < 1000.0
```

## UI Components

### 1. Validation Panel
Main interface for managing validation rules with tabs:
- Rule Library - Browse and manage all rules
- Templates - Pre-built rule templates
- Data Quality - Column-level quality analysis
- Cross Pipeline - Pipeline comparison tools

### 2. Rule Library View
Features:
- Search and filter by rule type and severity
- Enable/disable rules
- Edit rule configurations
- View rule metadata and tags

### 3. Data Quality View
Displays comprehensive metrics:
- Quality scores (completeness, uniqueness, consistency, etc.)
- Basic statistics (mean, median, std dev, etc.)
- Advanced statistics (skewness, kurtosis, entropy)
- Outlier analysis with severity distribution
- Pattern analysis for text/categorical data

## Template System

Pre-built templates for common validation scenarios:

### Available Templates
1. **Email Validation** - Validates email format using regex
2. **Age Range Validation** - Ensures ages are within specified bounds
3. **Data Completeness** - Checks minimum data completeness thresholds
4. **Financial Amount Validation** - Validates positive amounts within limits
5. **Phone Number Validation** - Validates phone number formats

### Creating Rules from Templates
```rust
let mut parameters = HashMap::new();
parameters.insert("column".to_string(), "customer_email".to_string());
parameters.insert("min_completeness".to_string(), "95".to_string());

let rule = template_service.create_rule_from_template(
    "email_validation",
    parameters,
    "Customer Email Validation".to_string(),
    vec!["customer_email".to_string()],  // applies_to_columns
    vec![]                                // applies_to_nodes
)?;
```

## Execution Contexts

Rules can be executed at different points in the pipeline:
- `PreExecution` - Before pipeline starts
- `PostNode` - After each node execution
- `PostExecution` - After pipeline completes
- `OnDataChange` - When data is modified

## Best Practices

1. **Start with Templates** - Use pre-built templates and customize as needed
2. **Use Appropriate Severity** - Error for critical issues, Warning for important checks, Info for notifications
3. **Tag Rules** - Use tags for organization (e.g., "financial", "compliance", "data-quality")
4. **Test Incrementally** - Test rules on sample data before enabling in production
5. **Monitor Performance** - Complex rules may impact pipeline performance
6. **Document Custom Rules** - Add clear descriptions for custom validation logic

## Integration with Pipeline

The validation framework integrates seamlessly with the pipeline executor:

```rust
// In pipeline execution
let validation_results = validation_engine.validate_pipeline(
    &pipeline,
    ExecutionContext::PostNode,
    Some(&node.name),
    node.output_df.as_deref()
);

// Check results
for result in validation_results {
    if !result.passed && result.severity == RuleSeverity::Error {
        // Handle validation failure
    }
}
```

## Future Enhancements

1. **Rule Version Control** - Track rule changes over time
2. **Rule Performance Metrics** - Monitor rule execution times
3. **Machine Learning Integration** - Auto-generate rules based on data patterns
4. **Collaborative Rule Management** - Share rules across teams
5. **Real-time Validation** - Stream processing support