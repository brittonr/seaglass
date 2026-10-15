# Seaglass Expression Language Extension: Aggregation-Based Validation

## Overview
This document outlines the design for extending Seaglass's expression language to support aggregation-based validations, particularly for financial balance checks and other cross-row validations.

## Use Cases

### 1. Financial Balance Validation
Validate that debits equal credits for each company:
```sql
SUM(DebitAmount) GROUP BY CompanyCode = SUM(CreditAmount) GROUP BY CompanyCode
```

### 2. Data Completeness Validation
Check that all required records exist:
```sql
COUNT(*) GROUP BY ProductID >= 1
```

### 3. Statistical Anomaly Detection
Identify outliers in grouped data:
```sql
Amount <= AVG(Amount) GROUP BY Category * 3
```

## Proposed Expression Syntax Extensions

### 1. GROUP BY Clause in Expressions
```sql
-- Basic aggregation with grouping
SUM(Amount) GROUP BY (Company, Department)

-- Multiple aggregations
COUNT(*) GROUP BY Category WHERE Status = 'Active'

-- Nested grouping
SUM(Sales) GROUP BY Region HAVING SUM(Sales) > 10000
```

### 2. Window Functions with OVER Clause
```sql
-- Running totals
SUM(Amount) OVER (PARTITION BY Account ORDER BY Date)

-- Rank within groups
RANK() OVER (PARTITION BY Department ORDER BY Salary DESC)

-- Moving averages
AVG(Price) OVER (PARTITION BY Product ORDER BY Date ROWS BETWEEN 2 PRECEDING AND CURRENT ROW)
```

### 3. Cross-Group Validation Expressions
```sql
-- Balance validation
SUM(DebitAmount) GROUP BY CompanyCode = SUM(CreditAmount) GROUP BY CompanyCode

-- Ratio validation
SUM(Expenses) GROUP BY Department / SUM(Revenue) GROUP BY Department <= 0.8

-- Cross-table validation (future)
COUNT(*) FROM orders GROUP BY CustomerID = COUNT(*) FROM customers WHERE Status = 'Active'
```

## Implementation Design

### 1. AST Extensions

```rust
// Extend the Expression enum
pub enum Expression {
    // ... existing variants ...
    
    // Aggregation with grouping
    Aggregate {
        function: AggregateFunction,
        expr: Option<Box<Expression>>,
        group_by: Vec<Expression>,
        having: Option<Box<Expression>>,
        where_clause: Option<Box<Expression>>,
    },
    
    // Window function
    Window {
        function: WindowFunction,
        partition_by: Vec<Expression>,
        order_by: Vec<(Expression, SortOrder)>,
        frame: Option<WindowFrame>,
    },
    
    // Group reference for validation
    GroupRef {
        name: String,
        group_by: Vec<Expression>,
    },
}

pub enum AggregateFunction {
    Count,
    Sum,
    Avg,
    Min,
    Max,
    StdDev,
    Variance,
    // ... more as needed
}

pub enum WindowFrame {
    Rows { start: FrameBound, end: FrameBound },
    Range { start: FrameBound, end: FrameBound },
}
```

### 2. Parser Extensions

```rust
// Example parser rule for GROUP BY
fn parse_aggregate_expression(input: &str) -> Result<Expression> {
    // Parse: SUM(column) GROUP BY (col1, col2) WHERE condition HAVING having_condition
    let parts = parse_aggregate_parts(input)?;
    
    Ok(Expression::Aggregate {
        function: parts.function,
        expr: parts.target_expr,
        group_by: parts.group_by_columns,
        having: parts.having_clause,
        where_clause: parts.where_clause,
    })
}
```

### 3. Evaluation Strategy

#### For Transformations:
1. **Lazy Evaluation**: Use Polars' lazy API for efficient aggregation
2. **Multi-step Processing**: 
   - First, compute aggregations
   - Then, join results back to original data
   - Finally, apply validation expressions

#### For Validations:
1. **Pre-compute Aggregations**: Calculate all required aggregates upfront
2. **Expression Evaluation**: Evaluate validation expressions using computed values
3. **Result Mapping**: Map validation results back to original rows

### 4. New Transformation Types

```toml
# Aggregation transformation
[[nodes]]
id = "aggregate_1"
name = "Calculate Company Totals"
node_type = "transformation"
transformation_type = "aggregate"
config = {
    aggregations = [
        { name = "total_debits", expression = "SUM(DebitAmount)" },
        { name = "total_credits", expression = "SUM(CreditAmount)" },
        { name = "transaction_count", expression = "COUNT(*)" }
    ],
    group_by = ["CompanyCode"],
    output_mode = "append"  # or "replace" to output only aggregated data
}

# Balance validation using aggregations
[[nodes]]
id = "validation_1"
name = "Validate Company Balances"
node_type = "transformation"
transformation_type = "validation"
config = {
    validation_mode = "fail",
    rules = [
        {
            name = "Debit Credit Balance",
            expression = "SUM(DebitAmount) GROUP BY CompanyCode = SUM(CreditAmount) GROUP BY CompanyCode",
            severity = "error",
            message = "Company {CompanyCode} has unbalanced debits ({total_debits}) and credits ({total_credits})"
        }
    ]
}
```

## Integration with Existing System

### 1. Polars Integration
```rust
// Convert aggregation expression to Polars
fn to_polars_aggregate(expr: &Expression) -> Result<Expr> {
    match expr {
        Expression::Aggregate { function, expr, group_by, .. } => {
            let agg_expr = match function {
                AggregateFunction::Sum => col(expr).sum(),
                AggregateFunction::Count => count(),
                // ... other functions
            };
            
            // Apply groupby in the transformation logic
            Ok(agg_expr)
        }
        _ => // ... handle other cases
    }
}
```

### 2. Validation Pipeline Integration
```rust
// New validation evaluator for aggregation-based rules
pub struct AggregateValidationEvaluator {
    // Cache computed aggregations
    aggregation_cache: HashMap<String, DataFrame>,
}

impl AggregateValidationEvaluator {
    pub fn validate(&mut self, df: &DataFrame, rule: &ValidationRule) -> Result<ValidationResult> {
        // 1. Extract aggregation requirements from expression
        let aggregations = extract_aggregations(&rule.expression)?;
        
        // 2. Compute required aggregations
        for agg in aggregations {
            if !self.aggregation_cache.contains_key(&agg.cache_key()) {
                let result = compute_aggregation(df, &agg)?;
                self.aggregation_cache.insert(agg.cache_key(), result);
            }
        }
        
        // 3. Evaluate validation expression using cached aggregations
        evaluate_with_aggregations(&rule.expression, &self.aggregation_cache)
    }
}
```

## Examples

### 1. GL Balance Validation
```toml
[[nodes]]
id = "balance_check"
name = "Validate GL Balance"
node_type = "transformation"
transformation_type = "validation"
config = {
    validation_mode = "fail",
    rules = [
        {
            name = "Company Balance Check",
            expression = "ABS(SUM(DebitAmount) GROUP BY CompanyCode - SUM(CreditAmount) GROUP BY CompanyCode) < 0.01",
            severity = "error",
            message = "Company {CompanyCode} is out of balance by {balance_diff}"
        },
        {
            name = "Department Budget Check",
            expression = "SUM(Amount) GROUP BY (CompanyCode, Department) <= budget_limit",
            severity = "warning"
        }
    ]
}
```

### 2. Data Quality Validation
```toml
[[nodes]]
id = "quality_check"
name = "Data Quality Validation"
node_type = "transformation"
transformation_type = "validation"
config = {
    rules = [
        {
            name = "Completeness Check",
            expression = "COUNT(*) GROUP BY ProductID >= 1",
            severity = "error",
            message = "Product {ProductID} has no records"
        },
        {
            name = "Anomaly Detection",
            expression = "Amount <= AVG(Amount) GROUP BY Category * 3 + STDDEV(Amount) GROUP BY Category * 2",
            severity = "warning",
            message = "Potential outlier: Amount {Amount} exceeds normal range for {Category}"
        }
    ]
}
```

### 3. Cross-Period Validation
```toml
[[nodes]]
id = "period_validation"
name = "Period-over-Period Validation"
node_type = "transformation"
transformation_type = "validation"
config = {
    rules = [
        {
            name = "Monthly Growth Check",
            expression = """
                (SUM(Revenue) GROUP BY (Year, Month) - 
                 LAG(SUM(Revenue) GROUP BY (Year, Month)) OVER (ORDER BY Year, Month)) / 
                LAG(SUM(Revenue) GROUP BY (Year, Month)) OVER (ORDER BY Year, Month) 
                BETWEEN -0.5 AND 2.0
            """,
            severity = "warning",
            message = "Unusual growth rate of {growth_rate}% for {Year}-{Month}"
        }
    ]
}
```

## Implementation Status

### ✅ Phase 1: Basic Aggregation Support (COMPLETED)
- ✅ Implemented GROUP BY parsing in expressions
- ✅ Added SUM, COUNT, AVG, MIN, MAX, STDDEV, VARIANCE functions with grouping
- ✅ Support for simple balance validations
- ✅ Expression AST extended with Aggregate variant
- ✅ Parser recognizes GROUP BY syntax

### ✅ Phase 2: Core Features (COMPLETED)
- ✅ Aggregate evaluation engine using Polars LazyFrame
- ✅ Validation data structures support aggregate-level errors
- ✅ Execution logic handles aggregate expressions
- ✅ HAVING clause support in AST (evaluation pending)
- ✅ Multiple grouping columns supported

### ✅ Phase 3: UI Integration (COMPLETED)
- ✅ AggregateValidationSummary component for summary display
- ✅ Data table shows indicators for aggregate-affected rows
- ✅ 10% opacity highlighting for affected rows
- ✅ Validation status shows aggregate error counts
- ✅ Interactive drill-down features

### 🔄 Phase 4: Advanced Features (FUTURE)
- ⏳ Window functions (OVER clause parsing exists, evaluation pending)
- ⏳ Cross-DataFrame validations
- ⏳ Performance optimizations with caching
- ⏳ Aggregate transformation type (separate from validation)

## Benefits

1. **Financial Integrity**: Built-in support for balance validations
2. **Data Quality**: Advanced statistical validations
3. **Flexibility**: SQL-like syntax familiar to analysts
4. **Performance**: Leverages Polars' efficient aggregation engine
5. **Reusability**: Generic approach works for many validation scenarios

## Migration Path

Existing pipelines continue to work unchanged. New features are opt-in through:
1. New transformation types (aggregate, window)
2. Extended expression syntax in validation rules
3. Backward-compatible parser extensions