# Cross-Column Validation Guide

Cross-column validation allows you to validate relationships between multiple columns in your data. This is useful for ensuring data consistency and integrity across related fields.

## Overview

Cross-column validation is implemented through the WHERE clause syntax in pipeline validation rules. Any column referenced in the WHERE clause that isn't quoted as a literal string will be treated as a column reference.

## Syntax

```toml
[pipeline.validation]
mode = "warn"  # or "fail"
where_clause = "column1 > column2"
```

## Examples

### 1. Date Range Validation

Ensure end dates are after start dates:

```toml
[[pipeline]]
id = "date_validation"
name = "Validate Date Ranges"
input_source = "file"

[pipeline.validation]
mode = "fail"
where_clause = "end_date > start_date"
```

### 2. Min/Max Range Validation

Ensure minimum values are less than or equal to maximum values:

```toml
[[pipeline]]
id = "range_validation"
name = "Validate Ranges"
input_source = "file"

[pipeline.validation]
mode = "warn"
where_clause = "min_value <= max_value"
```

### 3. Password Confirmation

Validate that password and confirmation fields match:

```toml
[[pipeline]]
id = "password_validation"
name = "Validate Password Match"
input_source = "file"

[pipeline.validation]
mode = "fail"
where_clause = "password == confirm_password"
```

### 4. Price Calculation Validation

Validate that calculated totals match expected values (with tolerance for floating point):

```toml
[[pipeline]]
id = "price_validation"
name = "Validate Price Calculations"
input_source = "file"

[pipeline.validation]
mode = "warn"
where_clause = "total >= (price * quantity - 0.01) AND total <= (price * quantity + 0.01)"
```

### 5. Complex Multi-Column Conditions

Combine multiple cross-column checks:

```toml
[[pipeline]]
id = "complex_validation"
name = "Complex Cross-Column Validation"
input_source = "file"

[pipeline.validation]
mode = "warn"
where_clause = "min_value <= current_value AND current_value <= max_value AND min_value < max_value"
```

### 6. Conditional Cross-Column Validation

Only validate relationships when certain conditions are met:

```toml
[[pipeline]]
id = "conditional_validation"
name = "Conditional Validation"
input_source = "file"

[pipeline.validation]
mode = "warn"
# Only validate discount if price is positive
where_clause = "(price <= 0) OR (discount_price < price)"
```

## Column vs Literal Values

The parser distinguishes between column references and literal values:

- **Column reference**: `status == active` (compares status column with active column)
- **String literal**: `status == 'active'` (compares status column with the string "active")
- **Numeric literal**: `age > 18` (compares age column with the number 18)

## Supported Operators

Cross-column validation supports all standard comparison operators:
- `==` or `=` (equality)
- `!=` or `<>` (inequality)
- `>` (greater than)
- `>=` (greater than or equal)
- `<` (less than)
- `<=` (less than or equal)

## Combining with Other Features

Cross-column validation can be combined with:
- AND/OR operators for complex conditions
- NOT operator for negation
- Mathematical expressions (e.g., `column1 * 2 > column2`)
- Conditional transformations

## Error Reporting

When validation fails:
- In `warn` mode: Violations are logged as warnings, processing continues
- In `fail` mode: Processing stops at the first violation
- Error reports include row numbers for easy debugging

## Performance Considerations

- Cross-column validations are evaluated using Polars' efficient columnar operations
- Complex expressions with multiple columns may impact performance on very large datasets
- Consider using `warn` mode during development to identify all violations at once

## Complete Example

Here's a complete pipeline demonstrating various cross-column validations:

```toml
version = "0.1.0"

[io]
input_files = ["data/orders.csv"]
output_file = "output/validated_orders.csv"

# First, validate date relationships
[[pipeline]]
id = "date_check"
name = "Date Validation"
input_source = "file"

[pipeline.validation]
mode = "warn"
where_clause = "order_date <= ship_date AND ship_date <= delivery_date"

# Then validate pricing
[[pipeline]]
id = "price_check"
name = "Price Validation"
input_source = "date_check"

[pipeline.validation]
mode = "warn"
where_clause = "subtotal == (unit_price * quantity) AND total == (subtotal + tax + shipping)"

# Finally, validate business rules
[[pipeline]]
id = "business_rules"
name = "Business Rule Validation"
input_source = "price_check"

[pipeline.validation]
mode = "fail"
# Express shipments must ship within 2 days
where_clause = "(shipping_type != 'express') OR (ship_date <= order_date + 2)"
```

This pipeline ensures data integrity across multiple related columns, catching inconsistencies early in the data processing pipeline.