# Seaglass Expressions

A unified expression language for data validation and transformation in Seaglass. This crate provides a SQL-like syntax that can be used for filtering data (WHERE clauses), validating data, and transforming data.

## Features

- **SQL-like syntax** - Familiar syntax for users coming from SQL backgrounds
- **Type-safe** - Expressions are parsed into a strongly-typed AST
- **Polars integration** - Expressions can be converted to Polars expressions for efficient data processing
- **Comprehensive operators** - Support for comparison, logical, arithmetic, and string operations
- **Built-in functions** - Audited shared-engine subset for common string, numeric, date/time, aggregate, and conditional expressions; see `docs/sql-capability-inventory.md` for registry-only/planned entries
- **Pattern matching** - Support for LIKE, MATCHES (regex), and IN operators
- **Case expressions** - SQL-style CASE WHEN ... THEN ... ELSE ... END
- **Validation functions** - Built-in functions for common validation patterns (email, phone, etc.)

For `SELECT` statements, the shared engine supports equality-key joins with
`ON` and `USING`. `RIGHT JOIN` preserves unmatched rows from the right-hand
relation, null-extending the left-hand columns; qualified `ON` keys remain
addressable through table aliases. The TPC-H correctness rail documents the
separately verified query subset in `tests/tpch/SUPPORT_MATRIX.md`.

## Usage

```rust
use seaglass_expressions::{parse, to_polars_expr};

// Parse an expression
let expr = parse("age >= 18 AND status = 'active'").unwrap();

// Convert to Polars expression for data processing
let polars_expr = to_polars_expr(&expr).unwrap();

// Use with a Polars DataFrame
let filtered_df = df.filter(&polars_expr).unwrap();
```

## Expression Syntax

### Comparison Operators

- `=` or `==` - Equal
- `!=` or `<>` - Not equal
- `<` - Less than
- `<=` - Less than or equal
- `>` - Greater than
- `>=` - Greater than or equal

```sql
age >= 18
price < 100.50
status = 'active'
created_at > '2024-01-01'
```

### Logical Operators

- `AND` - Logical AND
- `OR` - Logical OR
- `NOT` - Logical NOT

```sql
age >= 18 AND status = 'active'
country = 'US' OR country = 'CA'
NOT is_deleted
```

### Pattern Matching

#### LIKE Operator
SQL-style pattern matching with `%` (any characters) and `_` (single character):

```sql
email LIKE '%@gmail.com'
phone LIKE '555-___-____'
```

#### MATCHES Operator
Regular expression pattern matching:

```sql
email MATCHES '^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$'
phone MATCHES '^\d{3}-\d{3}-\d{4}$'
```

#### IN Operator
Check if value is in a list:

```sql
status IN ('active', 'pending', 'approved')
age NOT IN (13, 14, 15)
```

### BETWEEN Operator

Check if value is within a range:

```sql
age BETWEEN 18 AND 65
price NOT BETWEEN 10.0 AND 100.0
created_at BETWEEN '2024-01-01' AND '2024-12-31'
```

### NULL Checks

```sql
email IS NULL
phone IS NOT NULL
```

### Arithmetic Operators

- `+` - Addition
- `-` - Subtraction
- `*` - Multiplication
- `/` - Division
- `%` - Modulo

```sql
price * quantity
total / count
age + 5
discount_rate * 100
```

### String Concatenation

```sql
first_name || ' ' || last_name
```

### CASE Expressions

#### Searched CASE
```sql
CASE 
    WHEN age < 18 THEN 'minor'
    WHEN age >= 65 THEN 'senior'
    ELSE 'adult'
END
```

#### Simple CASE
```sql
CASE status
    WHEN 'active' THEN 1
    WHEN 'inactive' THEN 0
    ELSE -1
END
```

## Built-in Functions

This section lists functions currently exercised by the shared Polars-backed `WasmEngine` expression translator. Autocomplete metadata may include additional registry-only or planned entries; those are inventoried separately in `docs/sql-capability-inventory.md` and must not be treated as guaranteed executable support.

### Aggregate Functions

- `COUNT()` - Count all rows
- `COUNT(column)` - Count non-null values
- `SUM(column)` - Sum of values
- `AVG(column)` - Average of values
- `MIN(column)` - Minimum value
- `MAX(column)` - Maximum value
- `STDDEV(column)` / `STDDEV_POP(column)` - Sample / population standard deviation
- `VARIANCE(column)` / `VAR_POP(column)` - Sample / population variance
- `MEDIAN(column)` - Median value

`DISTINCT` works inside every aggregate (`COUNT(DISTINCT x)`, `SUM(DISTINCT x)`, ...)
and skips NULLs and repeated values. `HAVING` keeps the groups whose own aggregates
pass, including aggregates the SELECT list does not name.

### String Functions

- `LENGTH(str)` or `LEN(str)` - String length
- `UPPER(str)` or `UCASE(str)` - Convert to uppercase
- `LOWER(str)` or `LCASE(str)` - Convert to lowercase
- `TRIM(str)` - Remove leading and trailing spaces
- `LTRIM(str)` - Remove leading spaces
- `RTRIM(str)` - Remove trailing spaces
- `SUBSTRING(str, start, length)` or `SUBSTR(str, start, length)` - Return a 1-indexed substring
- `REPLACE(str, search, replace)` - Replace all occurrences
- `SPLIT(str, delimiter)` - Registry-only/planned for the shared engine
- `CONCAT(str1, str2, ...)` - Concatenate strings

### Numeric Functions

- `ABS(num)` - Absolute value
- `ROUND(num, decimals)` - Round to decimals
- `FLOOR(num)` - Floor numeric value
- `CEIL(num)` - Ceiling numeric value
- `CEILING(num)` - Registry-only/planned alias for the shared engine parser path
- `SQRT(num)` - Square root
- `POWER(base, exp)` or `POW(base, exp)` - Power
- `LOG(num)` - Registry-only/planned; currently fails closed with an explicit unsupported-current-engine diagnostic

### Date Functions

- `YEAR(date)` - Extract year
- `MONTH(date)` - Extract month
- `DAY(date)` - Extract day
- `HOUR(datetime)` - Extract hour
- `MINUTE(datetime)` - Extract minute
- `SECOND(datetime)` - Extract second
- `NOW()` / `CURRENT_TIMESTAMP` - Current datetime with explicit timestamp context
- `CURRENT_DATE` - Current date with explicit timestamp context
- `DATEDIFF`, `DATE_DIFF`, `DATEADD`, `DATE_ADD`, and `TODAY` are registry-only/planned and must not be promoted as shared-engine support without new tests

### Type Conversion Functions

Use SQL `CAST(value AS TYPE)` for currently supported scalar casts. `TO_INT`, `TO_FLOAT`, `TO_STRING`, `TO_DATE`, `TO_DATETIME`, `TO_BOOLEAN`, and related helper spellings are registry-only/planned.

### Value-Format Checks

- `IS_DATE(value)` - True when the value reads as a `%Y-%m-%d` date (the `ToDate` default); `2024-02-30` and `abc` are false
- `IS_DATETIME(value)` - True when the value reads as a `%Y-%m-%d %H:%M:%S` datetime (the `ToDateTime` default)
- `IS_BOOLEAN(value)` - True when the value, lowercased and trimmed, is one of `true`, `yes`, `1`, `y`, `t`, `false`, `no`, `0`, `n`, `f` (the `ToBoolean` defaults)

A value that does not read as the type, and a null, answers false instead of failing the query the way a strict `CAST` to a date does. The stdlib `V.is_type` helper uses them for its `date`, `datetime`, and `boolean` types.

### Conditional Functions

- `COALESCE(val1, val2, ...)` - Return first non-null value

`IF`, `NULLIF`, `NVL`, and `IFNULL` are registry-only/planned.

### Validation Functions

Validation helper functions such as `IS_EMAIL`, `IS_PHONE`, `IS_URL`, `IS_UUID`, `IS_NUMERIC`, `IS_ALPHA`, and `IS_ALPHANUMERIC` are registry-only/planned for the shared engine. Keep those checks in validation adapters or promote them with a separate OpenSpec and executable shared-engine tests.

## Column Names

Column names can be:
- Simple identifiers: `age`, `first_name`, `customer_id`
- Backtick-quoted for special characters: `` `column name` ``, `` `order-date` ``

## Examples

### Data Filtering

```sql
-- Customer filtering
age >= 18 AND country = 'US' AND status NOT IN ('blocked', 'suspended')

-- Date range
created_at >= '2024-01-01' AND created_at < '2025-01-01'

-- Pattern matching
email LIKE '%@company.com' AND NOT email LIKE '%@temp-%'

-- Complex conditions
(age >= 18 AND age <= 65) AND (status = 'active' OR status = 'premium')
```

### Data Validation

```sql
-- Email validation
email MATCHES '^[^@]+@[^@]+\.[^@]+$' AND email NOT LIKE '%@disposable.%'

-- Phone validation with specific format
phone MATCHES '^\+1-\d{3}-\d{3}-\d{4}$'

-- Cross-field validation
end_date > start_date AND end_date <= CURRENT_DATE

-- Required field validation
name IS NOT NULL AND LENGTH(TRIM(name)) > 0
```

### Data Transformation

```sql
-- Price calculation with discount
CASE 
    WHEN customer_type = 'premium' THEN price * 0.8
    WHEN customer_type = 'vip' THEN price * 0.7
    ELSE price
END

-- Name formatting
UPPER(SUBSTRING(first_name, 1, 1)) || LOWER(SUBSTRING(first_name, 2))

-- Age grouping
CASE 
    WHEN age < 18 THEN 'Under 18'
    WHEN age BETWEEN 18 AND 24 THEN '18-24'
    WHEN age BETWEEN 25 AND 34 THEN '25-34'
    WHEN age BETWEEN 35 AND 44 THEN '35-44'
    WHEN age BETWEEN 45 AND 54 THEN '45-54'
    WHEN age BETWEEN 55 AND 64 THEN '55-64'
    ELSE '65+'
END
```

## API

### Parsing

```rust
use seaglass_expressions::{parse, Expression};

// Parse expression string into AST
let expr: Expression = parse("age > 18")?;

// Get all column references in the expression
let columns = expr.get_columns(); // ["age"]
```

### Polars Integration

```rust
use seaglass_expressions::{parse, to_polars_expr};
use polars::prelude::*;

// Convert to Polars expression
let expr = parse("status = 'active' AND age >= 18")?;
let polars_expr = to_polars_expr(&expr)?;

// Use with DataFrame
let filtered = df.lazy().filter(polars_expr).collect()?;
```

### Direct Parser Usage

```rust
use seaglass_expressions::Parser;

// Create parser with input
let mut parser = Parser::new("age > 18");
let expr = parser.parse()?;
```

## Error Handling

The crate provides detailed error messages for:
- Syntax errors
- Unexpected tokens
- Invalid function arguments
- Type mismatches
- Unknown functions or operators

```rust
use seaglass_expressions::{parse, ExpressionError};

match parse("age >") {
    Ok(expr) => { /* ... */ }
    Err(ExpressionError::UnexpectedEof) => {
        println!("Expression incomplete");
    }
    Err(e) => {
        println!("Parse error: {}", e);
    }
}
```

## Performance Considerations

- Expressions are parsed once and can be reused multiple times
- The Polars evaluator generates optimized expressions that leverage Polars' lazy evaluation
- Complex expressions with many conditions should use appropriate parentheses to ensure correct evaluation order
- Regular expressions (MATCHES operator) are more expensive than LIKE patterns

## Future Enhancements

- Window functions for advanced analytics
- User-defined functions
- Expression optimization and simplification
- Type inference from schema
- Query planning and optimization hints