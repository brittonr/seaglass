# Transformations in Seaglass

## Overview

Transformations are the core building blocks of Seaglass pipelines. They allow you to clean, modify, and reshape your data as it flows through the pipeline.

### Catalog and execution ownership

The Add transformation picker lists the built-in transformations registered in
the shared native/WASM expression registry. Its parameter form comes from the
same registry metadata. A column selector appears only for column-scoped
transforms; dataset-scoped transforms such as `Filter`, `Sort`, `Deduplicate`,
`SqlQuery`, `Join`, and `ComputedColumn` configure their inputs in the parameter
form instead. `Sum`, `Count`, `Average`, `Min`, and `Max` still require a source
column selection. Without `group_by`, each broadcasts its aggregate across all
input rows; with `group_by`, each broadcasts its partition aggregate within
each group. Neither reduces the number of rows. Required parameters must be
supplied before Add succeeds; joins additionally need their input nodes
connected in the pipeline.

Startup fails with the missing name if a canonical shared built-in was not
registered. Native may include additional plugins; WASM defaults must match
the canonical built-in names exactly.

For `ComputedColumn`, the required `output_column` parameter also names the
created output column (no separate source-column selector is needed).

`Export`, `ConditionalSplit`, `RenameColumn`, `RemoveColumn`, and
`ReorderColumns` are **executor-managed**, not shared-registry expressions:
they operate on whole datasets, multiple outputs, or external I/O.
Column-management controls are separate from the shared-registry Add picker.
`ValueMap` and `Mapping` are **external**: the mapping integration registers
them separately and they do not belong to the default built-in picker.
`Export` and the three column-management operations placed in a pipeline node
execute at their configured positions among that node's other transformations,
rather than being ignored. An `Export` before a rename writes the original
column names; a later node result contains the renamed columns.

## Transformation Ordering with Index

All transformations now require an `index` field that controls their execution order. Transformations are executed in ascending order by index value, regardless of their position in the TOML file.

### Index Feature

```toml
# Transformations ALWAYS execute in index order (lowest to highest)
# File order is completely ignored - only index matters

[[pipeline.transformations]]
type = "Trim"
column = "email"
index = 10  # Executes first

[[pipeline.transformations]]
type = "LowerCase"
column = "email"
index = 20  # Executes second

# This appears last in file but executes first due to lowest index
[[pipeline.transformations]]
type = "NormalizeWhitespace"
column = "address"
index = 5  # Executes before all others
```

### Benefits

- **Logical Organization**: Group related transformations together in the file
- **Explicit Ordering**: Execution order is always clear from index values
- **Easy Reordering**: Change execution order by changing index values
- **No Ambiguity**: File position never affects execution order

### Index Rules

1. **Required**: Every transformation must have an `index` field
2. **Execution Order**: Transformations execute in ascending index order
3. **Same Index**: Transformations with identical index values maintain their file order
4. **Disabled**: Disabled transformations are skipped regardless of index

### Example: Grouping by Purpose

```toml
# Group 1: Data Cleaning (index 100-199)
[[pipeline.transformations]]
type = "Trim"
column = "first_name"
description = "Clean whitespace"
index = 100

[[pipeline.transformations]]
type = "Trim"
column = "last_name"
index = 101

# Group 2: Standardization (index 200-299)
[[pipeline.transformations]]
type = "Capitalize"
column = "first_name"
description = "Standardize names"
index = 200

[[pipeline.transformations]]
type = "LowerCase"
column = "email"
index = 201

# Group 3: Business Logic (index 300+)
[[pipeline.transformations]]
type = "ConditionalReplace"
column = "country"
where_clause = "country IN ('US', 'USA')"
index = 300
[pipeline.transformations.params]
value = "United States"
```

## WHERE Clause Support (New!)

Many transformations and validations now support SQL-like WHERE clauses as an alternative to the traditional condition syntax. This provides more powerful and familiar condition expressions with support for AND/OR logic and parentheses.

### WHERE Clause Syntax

```toml
# Simple WHERE clause
where_clause = "age >= 18 AND status = 'active'"

# Complex WHERE clause with OR and parentheses  
where_clause = "(age >= 21 AND country = 'US') OR (age >= 18 AND country IN ['CA', 'UK'])"

# Using pattern matching
where_clause = "email MATCHES '@gmail.com' AND created_date > '2023-01-01'"

# Multiple conditions
where_clause = "score >= 80 AND score <= 100 AND grade != 'F' AND (status = 'active' OR override = true)"

# Using NOT operator
where_clause = "NOT status = 'blocked'"
where_clause = "age >= 18 AND NOT (country IN ['restricted1', 'restricted2'])"
where_clause = "NOT email MATCHES '@spam.com' AND verified = true"
```

**Important**: The field name is `where_clause` not `where` in TOML files.

### Supported Features
- **Logical Operators**: AND, OR
- **Comparison Operators**: =, ==, !=, <>, <, >, <=, >=
- **Pattern Matching**: MATCHES with regex patterns (including predefined patterns)
- **IN Operator**: column IN ['value1', 'value2', ...]
- **Parentheses**: For grouping conditions
- **Case Insensitive**: AND/OR operators are case-insensitive

### Operator Precedence
- Parentheses have the highest precedence
- AND has higher precedence than OR
- Use parentheses to explicitly control evaluation order

Example showing precedence:
```toml
# This evaluates as: (age > 18 AND status = 'active') OR vip = true
where_clause = "age > 18 AND status = 'active' OR vip = true"

# Use parentheses to change the order:
where_clause = "age > 18 AND (status = 'active' OR vip = true)"
```

### Supported Operators
- **Comparison**: =, !=, <, >, <=, >=
- **Logical**: AND, OR, NOT
- **Special**: IN, MATCHES
- **Precedence**: NOT (highest) > AND > OR (lowest)
- **Parentheses**: Use to override default precedence

### Transformations Supporting WHERE
- ConditionalReplace
- ConditionalTransform
- ConditionalCast
- ConditionalNull
- Filter

## Transformation Categories

### Row-Based Transformations

#### Filter
Filters rows based on a condition, keeping only rows that match the specified criteria.

```toml
[[pipeline.nodes.transformations]]
type = "Filter"
params = { condition = "age >= 18" }
# No column needed - operates on entire rows

# Example conditions:
# "status == 'active'"
# "price > 100 AND quantity > 0"
# "email MATCHES ':email'"
# "category IN ['electronics', 'books']"
# "name IS NOT NULL"
# "date >= '2024-01-01'"
```

#### Deduplicate
Removes duplicate rows based on all columns or a specified subset of columns.

```toml
# Remove exact duplicates (all columns)
[[pipeline.nodes.transformations]]
type = "Deduplicate"
column = "_row"  # Special column for row operations
params = { keep = "first" }

# Deduplicate based on specific columns
[[pipeline.nodes.transformations]]
type = "Deduplicate" 
column = "_row"
params = {
    subset = '["email"]',  # JSON array of column names
    keep = "first"
}

# Deduplicate based on multiple columns
[[pipeline.nodes.transformations]]
type = "Deduplicate"
column = "_row"
params = {
    subset = '["name", "city"]',
    keep = "last"
}

# Remove all duplicates (keep none)
[[pipeline.nodes.transformations]]
type = "Deduplicate"
column = "_row"
params = {
    subset = '["email"]',
    keep = "none"  # Only keeps rows that appear exactly once
}
```

**Parameters:**
- `subset` (optional): JSON array of column names to consider for deduplication. If not specified, all columns are used.
- `keep`: Which occurrence to keep:
  - `"first"` (default): Keep the first occurrence
  - `"last"`: Keep the last occurrence
  - `"none"`: Remove all duplicate rows (only keep unique rows)

**Use Cases:**
- Remove duplicate customer records based on email
- Keep the most recent record per user (use `keep = "last"`)
- Find unique values across multiple columns
- Clean data before aggregations or joins
- Identify records that appear only once (use `keep = "none"`)

#### Sort
Sorts rows by one or more columns in ascending or descending order.

```toml
# Simple single column sort
[[pipeline.nodes.transformations]]
type = "Sort"
column = "_row"  # Special column for row operations
params = {
    by = '["name"]',           # JSON array of column names
    descending = '[false]',    # JSON array of booleans
    nulls_last = "true"        # Note: In Polars, this currently places nulls first
}

# Sort by multiple columns
[[pipeline.nodes.transformations]]
type = "Sort"
column = "_row"
params = {
    by = '["department", "salary"]',
    descending = '[false, true]',  # dept ascending, salary descending
    nulls_last = "true"
}

# Sort with nulls first
[[pipeline.nodes.transformations]]
type = "Sort"
column = "_row"
params = {
    by = '["email"]',
    descending = '[false]',
    nulls_last = "false"  # Place nulls at the beginning
}

# Complex multi-column sort with mixed order
[[pipeline.nodes.transformations]]
type = "Sort"
column = "_row"
params = {
    by = '["country", "age", "name"]',
    descending = '[false, true, false]',  # country ASC, age DESC, name ASC
    nulls_last = "true"
}
```

**Parameters:**
- `by`: JSON array of column names to sort by (order matters)
- `descending`: JSON array of booleans, one per column (true = descending, false = ascending)
- `nulls_last`: Controls null placement in sort order. Note: Due to Polars behavior, `true` currently places nulls first, `false` places them last (opposite of the parameter name)

**Use Cases:**
- Order customer records alphabetically
- Sort transactions by date (newest first)
- Rank products by price within categories
- Prepare data for reports with specific ordering requirements
- Create leaderboards or rankings

### Text Transformations

#### Capitalize
Converts all text to uppercase (legacy alias for UpperCase).
```toml
[[pipeline.nodes.transformations]]
type = "Capitalize"
column = "name"
```

#### UpperCase
Converts all text to uppercase.
```toml
[[pipeline.nodes.transformations]]
type = "UpperCase"
column = "country_code"
```

#### LowerCase
Converts all text to lowercase.
```toml
[[pipeline.nodes.transformations]]
type = "LowerCase"
column = "email"
```

#### Trim
Removes leading and trailing whitespace.
```toml
[[pipeline.nodes.transformations]]
type = "Trim"
column = "description"
```

### String Manipulation

#### Replace
Replaces occurrences of a substring with another string.
```toml
[[pipeline.nodes.transformations]]
type = "Replace"
column = "status"
params = { from = "N/A", to = "Unknown" }
```

#### Length
Creates a new column with the length of the string.
```toml
[[pipeline.nodes.transformations]]
type = "Length"
column = "description"
# Creates: description_length
```

#### Concatenate
Joins two columns together with an optional separator.
```toml
# Without separator (default)
[[pipeline.nodes.transformations]]
type = "Concatenate"
column = "first_name"
params = { other_column = "last_name" }
# Creates: JohnDoe

# With separator
[[pipeline.nodes.transformations]]
type = "Concatenate"
column = "first_name"
params = { other_column = "last_name", separator = " " }
# Creates: John Doe
```

#### Substring
Extracts a portion of the string.
```toml
[[pipeline.nodes.transformations]]
type = "Substring"
column = "product_code"
params = { start = "0", length = "3" }
```

#### PadLeft / PadRight
Pad UTF-8 text to a minimum **character** width (shorter strings are unchanged;
nulls remain null). `length` is a nonnegative integer no greater than 1,000,000.
`fill_char` must be exactly one Unicode character; it defaults to a literal space.
Convert numeric columns with `ToString` before applying string padding.
```toml
[[pipeline.nodes.transformations]]
type = "ToString"
column = "id"
index = 0

[[pipeline.nodes.transformations]]
type = "PadLeft"
column = "id"
index = 1
params = { length = "10", fill_char = "0" }
# "123" becomes "0000000123"

[[pipeline.nodes.transformations]]
type = "PadRight"
column = "category"
index = 2
params = { length = "8", fill_char = " " }
# "A" becomes "A       " (the fill space is significant)
```

#### Split
Splits a string and extracts a specific part.
```toml
[[pipeline.nodes.transformations]]
type = "Split"
column = "full_name"
params = { 
    delimiter = " ",
    index = "0"  # Get first part (0-based index)
}
# "John Doe" -> "John"
```

#### Contains
Checks if string contains a substring (returns boolean).
```toml
[[pipeline.nodes.transformations]]
type = "Contains"
column = "email"
params = { substring = "@gmail.com" }
output_mode = { customcolumn = "is_gmail" }
```

#### StartsWith / EndsWith
Checks if string starts or ends with a specific substring.
```toml
# Check if starts with prefix
[[pipeline.nodes.transformations]]
type = "StartsWith"
column = "product_code"
params = { prefix = "PROD-" }

# Check if ends with suffix
[[pipeline.nodes.transformations]]
type = "EndsWith"
column = "filename"
params = { suffix = ".csv" }
```

#### RemoveNonAlphanumeric
Removes all non-alphanumeric characters.
```toml
[[pipeline.nodes.transformations]]
type = "RemoveNonAlphanumeric"
column = "phone"
# "(555) 123-4567" -> "5551234567"
# "user@example.com" -> "userexamplecom"
# "hello-world!" -> "helloworld"
```

**Implementation Note:** Uses Polars' `map` with Rust's regex engine to properly remove all non-alphanumeric characters, ensuring consistent behavior across all input types.

#### NormalizeWhitespace
Normalizes all types of whitespace by replacing multiple spaces with single space and trimming.
```toml
[[pipeline.nodes.transformations]]
type = "NormalizeWhitespace"
column = "description"
# "  This   has    spaces  " -> "This has spaces"
# "Tab\tand\nnewline" -> "Tab and newline"
# "Unicode\u{00A0}spaces" -> "Unicode spaces"
```

**Features:**
- Handles regular spaces, tabs, newlines, and carriage returns
- Normalizes Unicode whitespace (non-breaking space, em/en spaces, thin spaces)
- Removes zero-width spaces entirely
- Collapses any number of consecutive spaces efficiently
- Trims leading and trailing whitespace
- Uses regex-based implementation for comprehensive whitespace handling

**Implementation Note:** Uses Polars' `map_elements` with Rust's regex engine to properly handle all whitespace patterns, overcoming Polars' native regex limitations.

### Numeric Transformations

#### Round
Rounds numbers to specified decimal places.
```toml
[[pipeline.nodes.transformations]]
type = "Round"
column = "price"
params = { decimals = "2" }
```

#### Abs
Returns the absolute value.
```toml
[[pipeline.nodes.transformations]]
type = "Abs"
column = "balance"
```

#### Floor / Ceil
Rounds down or up to nearest integer.
```toml
[[pipeline.nodes.transformations]]
type = "Floor"
column = "rating"
```

#### Mathematical Operations
Basic arithmetic operations.
```toml
# Addition
[[pipeline.nodes.transformations]]
type = "Add"
column = "price"
params = { value = "10.5" }

# Subtraction
[[pipeline.nodes.transformations]]
type = "Subtract"
column = "total"
params = { value = "5" }

# Multiplication
[[pipeline.nodes.transformations]]
type = "Multiply"
column = "quantity"
params = { value = "1.1" }

# Division
[[pipeline.nodes.transformations]]
type = "Divide"
column = "total"
params = { value = "100" }

# Power/Exponentiation
[[pipeline.nodes.transformations]]
type = "Power"
column = "base"
params = { exponent = "2" }  # Squares the value

# Square Root
[[pipeline.nodes.transformations]]
type = "Sqrt"
column = "value"

# Logarithm
[[pipeline.nodes.transformations]]
type = "Log"
column = "value"
# Natural log by default

# Logarithm with custom base
[[pipeline.nodes.transformations]]
type = "Log"
column = "value"
params = { base = "10" }  # Log base 10

# Modulo (remainder)
[[pipeline.nodes.transformations]]
type = "Mod"
column = "value"
params = { divisor = "10" }  # value % 10
```

### Date/Time Transformations

#### ParseDate
Parses string to date using specified format.
```toml
[[pipeline.nodes.transformations]]
type = "ParseDate"
column = "date_string"
params = { format = "%Y-%m-%d" }
```

#### FormatDate
Formats date to string using specified format.
```toml
[[pipeline.nodes.transformations]]
type = "FormatDate"
column = "timestamp"
params = { format = "%Y-%m-%d %H:%M:%S" }
```

#### Date Extraction
Extract components from dates.
```toml
# Extract year
[[pipeline.nodes.transformations]]
type = "ExtractYear"
column = "order_date"

# Extract month (1-12)
[[pipeline.nodes.transformations]]
type = "ExtractMonth"
column = "order_date"

# Extract day of month (1-31)
[[pipeline.nodes.transformations]]
type = "ExtractDay"
column = "order_date"

# Extract hour (0-23)
[[pipeline.nodes.transformations]]
type = "ExtractHour"
column = "timestamp"

# Extract minute (0-59)
[[pipeline.nodes.transformations]]
type = "ExtractMinute"
column = "timestamp"

# Extract weekday (1-7, where 1 is Monday)
[[pipeline.nodes.transformations]]
type = "ExtractWeekday"
column = "date"

# Extract quarter (1-4)
[[pipeline.nodes.transformations]]
type = "ExtractQuarter"
column = "date"
```

#### Date Arithmetic
Add or subtract days from dates.
```toml
# Add days to a date
[[pipeline.nodes.transformations]]
type = "AddDays"
column = "start_date"
params = { days = "30" }

# Subtract days from a date
[[pipeline.nodes.transformations]]
type = "SubtractDays"
column = "end_date"
params = { days = "7" }

# Calculate difference between two dates
[[pipeline.nodes.transformations]]
type = "DateDiff"
column = "start_date"
params = { 
    other_column = "end_date",
    unit = "days"  # Options: days, hours, minutes
}
# Result: Numeric value representing the difference (end_date - start_date)
```

**DateDiff Notes:**
- Calculates `other_column - column` (end_date - start_date in the example)
- Returns positive values when other_column is later than column
- Returns negative values when other_column is earlier than column
- Both columns must contain valid date/datetime values
- Automatically handles type conversion between date formats
- Result is always a numeric (float) value

### Regular Expression Transformations

#### RegexValidate
Validates if text matches a pattern (returns boolean).
```toml
[[pipeline.nodes.transformations]]
type = "RegexValidate"
column = "email"
params = { pattern = ":email" }
```

#### RegexExtract
Extracts text matching a pattern.
```toml
[[pipeline.nodes.transformations]]
type = "RegexExtract"
column = "log_line"
params = { pattern = "ERROR: (.*)", group = "1" }
```

#### RegexReplace
Replaces text matching a pattern.
```toml
[[pipeline.nodes.transformations]]
type = "RegexReplace"
column = "phone"
params = { pattern = "[^0-9]", replacement = "" }
# "(555) 123-4567" -> "5551234567"

# Replace multiple digits with X
[[pipeline.nodes.transformations]]
type = "RegexReplace"
column = "text"
params = { pattern = "\\d+", replacement = "X" }
# "Order #12345" -> "Order #X"

# Remove all whitespace
[[pipeline.nodes.transformations]]
type = "RegexReplace"
column = "code"
params = { pattern = "\\s+", replacement = "" }
# "AB 123 CD" -> "AB123CD"
```

**Implementation Note:** Uses Polars' `map` with Rust's regex engine for proper regex pattern matching and replacement, ensuring all standard regex features work correctly.

### Type Conversion Transformations

#### ToInt
Converts values to integer type.
```toml
[[pipeline.nodes.transformations]]
type = "ToInt"
column = "string_number"
# "123" -> 123
# "123.45" -> 123 (truncates decimal)
```

#### ToFloat
Converts values to floating point type.
```toml
[[pipeline.nodes.transformations]]
type = "ToFloat"
column = "integer_value"
# 123 -> 123.0
# "123.45" -> 123.45
```

#### ToString
Converts values to string type.
```toml
[[pipeline.nodes.transformations]]
type = "ToString"
column = "numeric_id"
# 12345 -> "12345"
# 123.45 -> "123.45"
```

#### ToDate
Parses string to date with optional format.
```toml
# Default format
[[pipeline.nodes.transformations]]
type = "ToDate"
column = "date_string"

# With custom format
[[pipeline.nodes.transformations]]
type = "ToDate"
column = "date_string"
params = { format = "%Y-%m-%d" }
```

### Conditional Transformations

#### ConditionalReplace
Replaces values based on a condition.
```toml
# Traditional condition syntax
[[pipeline.nodes.transformations]]
type = "ConditionalReplace"
column = "status"
params = {
    condition = "age < 18",
    then_value = "minor",
    else_value = "adult"
}

# Using WHERE clause syntax (recommended for complex conditions)
[[pipeline.nodes.transformations]]
type = "ConditionalReplace"
column = "category"
where_clause = "(age >= 21 AND country = 'US') OR (age >= 18 AND country IN ['CA', 'UK'])"
params = {
    then_value = "eligible",
    else_value = "not_eligible"
}
output_mode = { custom = "eligibility_status" }
```

#### ConditionalTransform
Applies different transformations based on conditions.
```toml
# Traditional condition syntax
[[pipeline.nodes.transformations]]
type = "ConditionalTransform"
column = "price"
params = {
    condition = "currency == 'EUR'",
    then_transform = '{"type": "Multiply", "params": {"value": "1.1"}}',
    else_transform = '{"type": "Round", "params": {"decimals": "2"}}'
}

# Using WHERE clause for complex conditions
[[pipeline.nodes.transformations]]
type = "ConditionalTransform"
column = "price"
where_clause = "(currency = 'EUR' AND region = 'EU') OR (currency = 'GBP' AND country = 'UK')"
params = {
    then_transform = '{"type": "Multiply", "params": {"value": "1.1"}}',
    else_transform = '{"type": "Round", "params": {"decimals": "2"}}'
}
```

#### ConditionalCast
Changes data type based on conditions.
```toml
[[pipeline.nodes.transformations]]
type = "ConditionalCast"
column = "value"
params = {
    condition = "type == 'numeric'",
    then_type = "Float64",
    else_type = "String"
}
```

#### ConditionalNull
Sets or removes null values based on conditions.
```toml
[[pipeline.nodes.transformations]]
type = "ConditionalNull"
column = "email"
params = {
    condition = "email == ''",
    set_null = "true"
}
```

## Transformation Output Modes

Every transformation in Seaglass can be configured to handle its output in one of three ways:

### 1. Replace Mode (Default)
The transformation replaces the original column with the transformed value.
```toml
[[pipeline.nodes.transformations]]
type = "UpperCase"
column = "name"
output_mode = "replace"  # Optional, this is the default
```

### 2. New Column Mode
Creates a new column with an auto-generated name following the pattern: `{original_column}_{transformation_type}`
```toml
[[pipeline.nodes.transformations]]
type = "RegexValidate"
column = "email"
output_mode = "newcolumn"
# Creates: email_RegexValidate
```

### 3. Custom Column Mode
Creates a new column with a custom name you specify.
```toml
[[pipeline.nodes.transformations]]
type = "Length"
column = "description"
output_mode = { custom = "description_length" }
# Creates: description_length
```

### When to Use Each Mode

**Replace Mode** - Use when:
- Cleaning or standardizing data (UpperCase, Trim, etc.)
- The original value is no longer needed
- Saving memory by not duplicating columns

**New Column Mode** - Use when:
- You need to preserve the original data
- Creating derived columns (Length, RegexValidate, etc.)
- Building feature columns for analysis

**Custom Column Mode** - Use when:
- You need specific column names for downstream processing
- Following a naming convention in your pipeline
- Creating multiple variations of the same column

## Chaining Transformations

You can chain multiple transformations on the same column:

```toml
[[pipeline.nodes]]
id = "clean_email"
name = "Clean Email Data"

# First, lowercase all emails
[[pipeline.nodes.transformations]]
type = "LowerCase"
column = "email"

# Then trim whitespace
[[pipeline.nodes.transformations]]
type = "Trim"
column = "email"

# Finally, validate format
[[pipeline.nodes.transformations]]
type = "RegexValidate"
column = "email"
params = { pattern = ":email" }
```

## Best Practices

1. **Order matters** - Transformations are applied sequentially
2. **Test incrementally** - Add transformations one at a time
3. **Use appropriate types** - Ensure column data types match transformation requirements
4. **Document complex logic** - Add comments for conditional transformations
5. **Consider performance** - Some transformations are more expensive than others
6. **Validate results** - Use RegexValidate or validations to ensure quality

## Common Patterns

### Data Cleaning Pipeline
```toml
[[pipeline.nodes]]
id = "clean_data"
name = "Data Cleaning"

# Remove extra spaces
[[pipeline.nodes.transformations]]
type = "Trim"
column = "name"

# Standardize case
[[pipeline.nodes.transformations]]
type = "Capitalize"
column = "name"

# Fix missing values
[[pipeline.nodes.transformations]]
type = "Replace"
column = "status"
params = { from = "", to = "Unknown" }
```

### Data Standardization
```toml
[[pipeline.nodes]]
id = "standardize"
name = "Standardize Formats"

# Standardize phone numbers
[[pipeline.nodes.transformations]]
type = "RegexReplace"
column = "phone"
params = { pattern = "[-.\\s()]", replacement = "" }

# Standardize dates
[[pipeline.nodes.transformations]]
type = "ParseDate"
column = "date"
params = { format = "%m/%d/%Y" }

[[pipeline.nodes.transformations]]
type = "FormatDate"
column = "date"
params = { format = "%Y-%m-%d" }
```

### Data Enrichment with Output Modes
```toml
[[pipeline.nodes]]
id = "enrich"
name = "Enrich Data"

# Add calculated fields with custom column name
[[pipeline.nodes.transformations]]
type = "Multiply"
column = "quantity"
params = { value = "price" }
output_mode = { custom = "total_value" }
# Creates: total_value

# Add validation flags preserving original
[[pipeline.nodes.transformations]]
type = "RegexValidate"
column = "email"
params = { pattern = ":email" }
output_mode = "newcolumn"
# Creates: email_RegexValidate

# Create age category in new column
[[pipeline.nodes.transformations]]
type = "ConditionalReplace"
column = "age"
params = {
    condition = "age >= 65",
    then_value = "Senior",
    else_value = "Non-Senior"
}
output_mode = { custom = "age_category" }
# Creates: age_category (original age column preserved)
```

### Complex WHERE Clause Examples
```toml
[[pipeline.nodes]]
id = "complex_conditions"
name = "Complex Conditional Logic"

# Example 1: Business rules with multiple conditions
[[pipeline.nodes.transformations]]
type = "ConditionalReplace"
column = "risk_level"
where_clause = "(credit_score < 600 AND income < 50000) OR (debt_ratio > 0.5 AND payment_history = 'poor')"
params = {
    then_value = "high_risk",
    else_value = "normal_risk"
}
output_mode = { custom = "risk_assessment" }

# Example 2: Region-based pricing with nested conditions
[[pipeline.nodes.transformations]]
type = "ConditionalTransform"
column = "price"
where_clause = "((country IN ['US', 'CA'] AND currency = 'USD') OR (country IN ['UK', 'IE'] AND currency = 'GBP')) AND product_type != 'digital'"
params = {
    then_transform = '{"type": "Multiply", "params": {"value": "1.2"}}',
    else_transform = '{"type": "Round", "params": {"decimals": "2"}}'
}

# Example 3: Filter with complex eligibility criteria
[[pipeline.nodes.transformations]]
type = "Filter"
where_clause = "(age >= 21 AND country = 'US' AND state != 'CA') OR (age >= 18 AND country IN ['CA', 'UK', 'AU']) OR (age >= 16 AND parental_consent = true)"
description = "Keep only eligible participants"

# Example 4: Multi-condition data quality check
[[pipeline.nodes.validations]]
where_clause = "email MATCHES ':email' AND phone MATCHES ':phone' AND (postal_code MATCHES '^[0-9]{5}$' OR country != 'US')"
mode = "Fail"
error_message = "Invalid contact information"
```
