# Aggregate Validation Guide

This guide explains how to use Seaglass's aggregate validation feature to validate data at the group level, such as checking financial balances, data completeness, and statistical anomalies.

## Overview

Aggregate validations allow you to validate conditions that apply to groups of rows rather than individual rows. This is essential for:
- Financial balance validation (debits = credits)
- Data completeness checks (minimum records per group)
- Statistical anomaly detection
- Cross-group comparisons

## Syntax

### Basic GROUP BY

```sql
SUM(amount) GROUP BY company > 10000
```

### Multiple Grouping Columns

```sql
COUNT(*) GROUP BY (company, department) >= 5
```

### Comparing Aggregates

```sql
SUM(debit) GROUP BY account = SUM(credit) GROUP BY account
```

### With HAVING Clause

```sql
AVG(salary) GROUP BY department HAVING COUNT(*) > 10 > 50000
```

## Supported Aggregate Functions

- `COUNT(*)` or `COUNT(column)` - Count rows
- `SUM(column)` - Sum values
- `AVG(column)` - Average values
- `MIN(column)` - Minimum value
- `MAX(column)` - Maximum value
- `STDDEV(column)` - Standard deviation
- `VARIANCE(column)` - Variance
- `MEDIAN(column)` - Median value

## Examples

### 1. Financial Balance Validation

Check that debits equal credits for each company:

```toml
[[nodes.validations]]
name = "Balance Check"
expression = "ABS(SUM(debit) GROUP BY company - SUM(credit) GROUP BY company) < 0.01"
error_message = "Company {company} has unbalanced transactions"
mode = "fail"
color = "#FF5733"
tags = ["financial", "critical"]
```

### 2. Data Completeness

Ensure each store has at least 3 product records:

```toml
[[nodes.validations]]
name = "Product Variety"
expression = "COUNT(*) GROUP BY store >= 3"
error_message = "Store {store} has insufficient product variety"
mode = "warn"
```

### 3. Statistical Anomaly Detection

Flag amounts that exceed 2 standard deviations from the mean:

```toml
[[nodes.validations]]
name = "Outlier Detection"
expression = "amount <= AVG(amount) GROUP BY category + 2 * STDDEV(amount) GROUP BY category"
error_message = "Potential outlier in {category}: amount {amount}"
mode = "warn"
color = "#9B59B6"
```

### 4. Ratio Validation

Check expense ratios by department:

```toml
[[nodes.validations]]
name = "Expense Ratio"
expression = """
SUM(CASE WHEN type = 'expense' THEN amount ELSE 0 END) GROUP BY dept / 
SUM(CASE WHEN type = 'revenue' THEN amount ELSE 0 END) GROUP BY dept <= 0.8
"""
error_message = "Department {dept} expense ratio exceeds 80%"
```

## How It Works

1. **Expression Parsing**: The validation expression is parsed to identify aggregate functions and GROUP BY clauses
2. **Aggregation**: Data is grouped and aggregated according to the expression
3. **Evaluation**: The condition is evaluated for each group
4. **Error Reporting**: Failed groups generate aggregate-level errors that track all affected rows

## UI Display

Aggregate validation errors are displayed differently from row-level errors:

### Summary Panel
- Shows aggregate errors in a dedicated panel above the data table
- Displays group values, affected row count, and computed aggregates
- Allows drilling down to see affected rows

### Table Highlighting
- Affected rows are highlighted with 10% opacity (vs 30% for cell errors)
- Row indicators (⚠️) mark rows belonging to failed groups
- Hover tooltips show group-level error details

### Interactive Features
- Click "Highlight Affected Rows" to emphasize specific groups
- Expandable details show aggregate calculations
- Filter table to show only affected rows

## Best Practices

1. **Use Meaningful Group Keys**: Choose grouping columns that represent logical business entities
2. **Set Appropriate Thresholds**: Use small tolerances for financial data (e.g., 0.01 for currency)
3. **Provide Context in Messages**: Include group values in error messages using `{column}` placeholders
4. **Tag Appropriately**: Use tags like "financial", "critical", "statistical" for categorization
5. **Choose Colors Wisely**: Use red for critical errors, orange for warnings, blue for info

## Performance Considerations

- Aggregate validations require scanning all rows in each group
- Use HAVING clauses to filter groups before validation
- Large datasets may benefit from pre-aggregation in earlier pipeline steps
- Consider indexing on grouping columns for better performance

## Limitations

- Window functions (ROW_NUMBER, RANK) have limited support
- Cross-DataFrame validations not yet supported
- Nested aggregations not supported
- Maximum of 10 grouping columns recommended

## Troubleshooting

### "Feature not supported" Error
Ensure you're using supported aggregate functions and syntax.

### No Errors Detected
- Check that your data actually has the expected groups
- Verify the expression logic (use < instead of > etc.)
- Enable verbose mode to see intermediate results

### Performance Issues
- Reduce the number of grouping columns
- Pre-filter data before validation
- Consider using sampling for initial testing

## Complete Example

```toml
[pipeline]
name = "Financial Validation Pipeline"
version = "1.0.0"

[[nodes]]
id = "input"
name = "Transaction Data"
node_type = "input"
file_type = "csv"

[[nodes]]
id = "add_amounts"
name = "Calculate Debit/Credit"
node_type = "transformation"
transformation_type = "add_column"
config = { 
    column_name = "debit", 
    expression = "CASE WHEN amount > 0 THEN amount ELSE 0 END" 
}
inputs = ["input"]

[[nodes]]
id = "balance_validation"
name = "Validate Balances"
node_type = "transformation"
transformation_type = "validation"
config = {
    validation_mode = "fail",
    rules = [
        {
            name = "Account Balance",
            expression = "ABS(SUM(debit) GROUP BY account - SUM(credit) GROUP BY account) < 0.01",
            severity = "error",
            message = "Account {account} is out of balance",
            color = "#FF5733",
            tags = ["financial", "balance", "critical"]
        },
        {
            name = "Daily Totals",
            expression = "SUM(amount) GROUP BY date != 0",
            severity = "warning",
            message = "Date {date} has zero total",
            color = "#F39C12"
        }
    ]
}
inputs = ["add_amounts"]

[[nodes]]
id = "output"
name = "Validated Data"
node_type = "output"
file_type = "csv"
inputs = ["balance_validation"]
```