# Aggregate Validation Guide

This guide explains how to use Seaglass's aggregate validation feature to validate data at the group level, such as checking financial balances, data completeness, and statistical anomalies.

## Overview

Aggregate validations allow you to validate conditions that apply to groups of rows rather than individual rows. This is essential for:
- Financial balance validation (debits = credits)
- Data completeness checks (minimum records per group)
- Statistical anomaly detection
- Cross-group comparisons

## Syntax

The syntax is intentionally constrained and is not standard SQL. A rule is one of:

```text
AGG(col) GROUP BY col1, col2
AGG(col) GROUP BY col1, col2 OP literal
AGG(col) GROUP BY col1, col2 OP AGG(col) GROUP BY col1, col2
```

`OP` is `=`, `==`, `!=`, `<>`, `<`, `<=`, `>`, or `>=`. Grouping columns are
separated by commas without parentheses, there is no `HAVING` clause, and
aggregates cannot be combined with arithmetic, `ABS`, `CASE`, or row-level
columns. A rule that uses them fails to execute and is reported as a validation
execution error.

### Basic GROUP BY

```sql
SUM(amount) GROUP BY company > 10000
```

### Multiple Grouping Columns

```sql
COUNT(*) GROUP BY company, department >= 5
```

### Comparing Aggregates

```sql
SUM(debit) GROUP BY account = SUM(credit) GROUP BY account
```

## Supported Aggregate Functions

- `COUNT(*)` or `COUNT(column)` - Count rows
- `SUM(column)` - Sum values
- `AVG(column)` - Average values
- `MIN(column)` - Minimum value
- `MAX(column)` - Maximum value
- `STDDEV(column)` - Sample standard deviation
- `STDDEV_POP(column)` - Population standard deviation
- `VARIANCE(column)` - Sample variance
- `VAR_POP(column)` - Population variance
- `COUNT_DISTINCT(column)` - Count distinct non-null values
- `MEDIAN(column)` - Median value

## Examples

Each example is one entry of a node's `validations` list, beside its
`transformations`.

### 1. Financial Balance Validation

Check that debits equal credits for each company. The comparison is exact, so
keep amounts in whole cents or round them in an earlier node with `Round`:

```nickel
{
  name = "Balance Check",
  expression = "SUM(debit) GROUP BY company = SUM(credit) GROUP BY company",
  error_message = "Company {company} has unbalanced transactions",
  mode = "fail",
  color = "#FF5733",
  tags = ["financial", "critical"],
},
```

### 2. Data Completeness

Ensure each store has at least 3 product records:

```nickel
{
  name = "Product Variety",
  expression = "COUNT(*) GROUP BY store >= 3",
  error_message = "Store {store} has insufficient product variety",
  mode = "warn",
},
```

### 3. Spread Check

Flag categories whose amounts vary by more than 100 (sample standard deviation):

```nickel
{
  name = "Amount Spread",
  expression = "STDDEV(amount) GROUP BY category <= 100",
  error_message = "Amounts in {category} vary too much",
  mode = "warn",
  color = "#9B59B6",
},
```

### 4. Comparing Rows With Their Group

A rule cannot compare a row with its group's average or divide one group
aggregate by another. Add the statistic as a column in an earlier node with the
`Average` or `Sum` transformation (`group_by`, `alias`), then validate that
column with an ordinary row-level rule such as `amount <= cat_avg * 1.5`.
Row-level messages do not interpolate `{column}` placeholders; aggregate
messages interpolate the grouping columns.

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
2. **Mind Exact Comparisons**: Aggregate comparisons have no tolerance, so keep currency in whole cents or round it in an earlier node
3. **Provide Context in Messages**: Include group values in error messages using `{column}` placeholders
4. **Tag Appropriately**: Use tags like "financial", "critical", "statistical" for categorization
5. **Choose Colors Wisely**: Use red for critical errors, orange for warnings, blue for info

## Performance Considerations

- Aggregate validations require scanning all rows in each group
- Filter rows in an earlier node to validate only the groups you need; there is no `HAVING` clause
- Large datasets may benefit from pre-aggregation in earlier pipeline steps

## Limitations

- A rule is a single `AGG(col) GROUP BY ...` comparison: no `HAVING`, parenthesized column lists, arithmetic, `ABS`, `CASE`, or row-level columns
- Window functions (`OVER`, `ROW_NUMBER`, `RANK`) are not supported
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

```nickel
{
  version = "1.0.0",
  metadata = { description = "Financial validation pipeline", author = "" },
  io = {
    input_files = ["transactions.csv"],
    output_file = "validated.csv",
    input_format = "csv",
    output_format = "csv",
  },
  pipeline = [
    {
      id = "balance_validation",
      name = "Validate Balances",
      input_source = "original",
      transformations = [],
      validations = [
        {
          name = "Account Balance",
          expression = "SUM(debit) GROUP BY account = SUM(credit) GROUP BY account",
          error_message = "Account {account} is out of balance",
          mode = "fail",
          severity = "error",
          color = "#FF5733",
          tags = ["financial", "balance", "critical"],
          enabled = true,
          active = true,
          index = 0,
        },
        {
          name = "Daily Totals",
          expression = "SUM(amount) GROUP BY date != 0",
          error_message = "Date {date} has zero total",
          mode = "warn",
          severity = "warning",
          color = "#F39C12",
          tags = ["financial"],
          enabled = true,
          active = true,
          index = 1,
        },
      ],
    },
  ],
}
```

With balanced accounts the run succeeds and logs one warning for any date that
totals zero; an unbalanced account fails the run with exit code 4 and publishes
no output.