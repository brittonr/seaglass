# Validations in Seaglass

## Overview

Seaglass provides a comprehensive validation system that allows you to ensure data quality throughout your transformation pipeline. Validations check data integrity and enforce business rules without modifying the data.

## WHERE Clause Support

Validations support SQL-like WHERE clauses as a more powerful alternative to individual conditions. This allows complex validation rules with AND/OR logic, including cross-column validation.

### Example
```toml
[pipeline.validation]
mode = "fail"
# All records must satisfy this WHERE clause
where_clause = "age >= 0 AND age <= 120 AND email MATCHES '@' AND (status = 'active' OR status = 'pending')"
```

### Complex WHERE Clause Examples
```toml
# Business rule validation
where_clause = "(customer_type = 'premium' AND credit_limit >= 10000) OR (customer_type = 'standard' AND credit_limit <= 5000)"

# Data quality checks with multiple conditions
where_clause = "order_date <= ship_date AND quantity > 0 AND (status != 'cancelled' OR refund_amount > 0)"

# Using IN operator with OR conditions
where_clause = "country IN ['US', 'CA', 'MX'] AND (age >= 18 OR parent_consent = true)"

# Cross-column validation (NEW!)
where_clause = "end_date > start_date AND min_value <= max_value"

# Nested parentheses for complex logic
where_clause = "(product_type = 'digital' OR (product_type = 'physical' AND warehouse_id IS NOT NULL)) AND price > 0"

# Using NOT operator
where_clause = "NOT status IN ['cancelled', 'refunded'] AND payment_received = true"
```

**Important**: The field name is `where_clause` not `where` in TOML files.

### Benefits of WHERE Clauses
- **Single Expression**: Define all validation logic in one place
- **Complex Logic**: Support for AND/OR operators and parentheses
- **Better Performance**: Single pass evaluation instead of multiple condition checks
- **SQL Familiarity**: Uses familiar SQL-like syntax
- **Operator Precedence**: AND has higher precedence than OR; use parentheses for clarity

### Supported Features
- **Operators**: =, !=, <, >, <=, >=, IN, MATCHES
- **Logical**: AND, OR, NOT
- **Boolean Literals**: `true` and `false` (unquoted)
- **Precedence**: NOT (highest) > AND > OR (lowest)
- **Examples with NOT**:
  - `NOT status = 'blocked'`
  - `NOT email MATCHES '@spam.com'`
  - `age >= 18 AND NOT (status IN ['blocked', 'suspended'])`
- **Boolean Examples**:
  - `is_active = true`
  - `verified != false`
  - `has_permission = true AND is_admin = false`

## Validation Modes

Each validation rule can operate in one of two modes:

### 1. **Warn Mode**
- Logs validation failures but keeps the data
- Useful for monitoring data quality without losing records
- Example: Warn about suspicious phone numbers but keep processing

### 2. **Fail Mode**
- Stops pipeline execution if validation fails
- Useful for critical data quality checks
- Example: Fail if required fields are missing

### Viewing warnings in the web editor

The Validation Results panel shows Warn-mode findings separately from Fail-mode errors. Its summary displays an error count and, when warnings exist, a separate warning count; the **Warnings** section lists each warning message. Warn-mode findings do not stop processing or turn the error count into a failure. Check this panel after applying a rule to distinguish retained data with warnings from rejected data with errors.

## Validation Conditions

Validations use a condition syntax that supports various operators:

### Comparison Operators
- `==` or `=` - Equal to
- `!=` or `<>` - Not equal to
- `>` - Greater than
- `>=` - Greater than or equal to
- `<` - Less than
- `<=` - Less than or equal to

### Pattern Matching
- `MATCHES` - Regex pattern matching
- Supports predefined patterns (see regex.md)

### Set Operations
- `IN` - Check if value is in a list

## Examples

### Basic Validation
```toml
[[pipeline.validations]]
name = "age_validation"
condition = "age >= 18"
mode = "Warn"
message = "Must be 18 or older"
```

### Email Validation with Predefined Pattern
```toml
[[pipeline.validations]]
name = "email_check"
condition = "email MATCHES ':email'"
mode = "Warn"
message = "Invalid email format"
```

### Multiple Value Check
```toml
[[pipeline.validations]]
name = "status_check"
condition = "status IN ['active', 'pending', 'completed']"
mode = "Fail"
message = "Invalid status value"
```

### Custom Regex Pattern
```toml
[[pipeline.validations]]
name = "product_code_check"
condition = "code MATCHES '^[A-Z]{3}-\\d{4}$'"
mode = "Fail"
message = "Invalid product code format"
```

## Cross-Column Validation

Validate relationships between multiple columns by referencing them directly in WHERE clauses:

```toml
# Ensure date relationships are correct
where_clause = "start_date <= end_date"

# Validate calculated fields
where_clause = "total == (price * quantity + tax)"

# Compare password fields
where_clause = "password == confirm_password"

# Complex multi-column rules
where_clause = "min_value <= current_value AND current_value <= max_value"
```

For more details, see the [Cross-Column Validation Guide](cross_column_validation.md).

## Node-Level Validations

Validations are applied at the node level in your pipeline:

```toml
[[pipeline.nodes]]
id = "validate_customer_data"
name = "Customer Data Validation"
input_source = "clean_data"

[[pipeline.nodes.validations]]
name = "email_validation"
condition = "email MATCHES ':email'"
mode = "Warn"
message = "Invalid email address"

[[pipeline.nodes.validations]]
name = "age_validation"
condition = "age >= 0 AND age <= 120"
mode = "Fail"
message = "Invalid age value"
```

## Validation Reports

When validations fail in Warn mode, Seaglass keeps processing and reports the violations.
Strict/Fail mode rejects invalid input and does not publish a successful output.

### Command Line Options
```bash
# Export validation errors and warnings as CSV
seaglass --validation-csv validation_findings.csv

# Export validation errors in key-value format
seaglass --validation-report validation_report.txt

# Log validation failures to a file
seaglass --log-file validation.log
```

### Report Contents
- Original row index for easy reference
- Column name that failed validation
- Actual value that failed
- Validation rule name
- Error message
- Node where validation failed

The CLI CSV uses `node_id,node_name,column,row,original_row,value,condition,message`.
Structured error records populate these fields; warn-mode findings use one row per
warning with its diagnostic in `message` and the unavailable structured fields
empty. A warn-mode run can succeed while still writing warning rows.

## Best Practices

1. **Use the Filter transformation** for data cleaning operations that remove rows
2. **Use Warn mode** for data quality monitoring
3. **Use Fail mode** for critical business rules
4. **Combine multiple validations** for comprehensive checks
5. **Use predefined patterns** for common formats (email, phone, etc.)
6. **Provide clear error messages** to help with debugging
7. **Order matters** - validations are applied in sequence

## Performance Considerations

- Validations are applied during pipeline execution
- Complex regex patterns may impact performance
- Consider using predefined patterns for better performance
