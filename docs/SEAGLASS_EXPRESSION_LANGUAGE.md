# Seaglass Expression Language Reference

## Table of Contents
1. [Introduction](#introduction)
2. [Basic Syntax](#basic-syntax)
3. [Data Types](#data-types)
4. [Operators](#operators)
5. [Functions](#functions)
6. [CASE Expressions](#case-expressions)
7. [Pattern Matching](#pattern-matching)
8. [NULL Handling](#null-handling)
9. [Type Conversion](#type-conversion)
10. [Advanced Examples](#advanced-examples)
11. [Best Practices](#best-practices)
12. [Common Patterns](#common-patterns)

## Introduction

The Seaglass Expression Language is a SQL-like expression language designed for data transformation, validation, and filtering within the Seaglass data pipeline system. It provides a powerful yet familiar syntax for working with columnar data.

This broad language reference includes registry-only/planned examples and is not, by itself, an executable shared-engine support matrix. Use `docs/sql-capability-inventory.md` for the current shared `WasmEngine` support boundary; registry-only examples must not be promoted as executable support without shared-engine tests.

### Key Features
- SQL-like syntax for familiarity
- Strong type system with automatic inference
- Comprehensive function library
- Pattern matching with regex support
- Null-safe operations
- Cross-column references
- Extensible architecture

## Basic Syntax

### Column References
Reference columns directly by name:
```sql
age > 18
status = 'active'
email IS NOT NULL
```

For columns with special characters or spaces, quote the name with backticks or double quotes. Both name a column; string literals use single quotes (see [Literals](#literals)):
```sql
`customer name` = 'John Doe'
"price (USD)" > 100
```

Inside a backtick-quoted name, double a backtick to represent one literal backtick. Inside a double-quoted name, double a double quote. The other quote character remains literal. Unterminated quoted names are syntax errors, not automatically repaired names:

```sql
`a``b` = 7       -- column named a`b
`a"b` = 99      -- column named a"b
"a""b" = 99     -- the same a"b column, using double quotes
```

### Literals
The language supports various literal types:

```sql
-- Numbers
42                    -- Integer
3.14                  -- Float
-17                   -- Negative integer
1.23e-4              -- Scientific notation

-- Strings (single quotes; a double-quoted "name" is a column, not a string)
'Hello, World!'
'It''s escaped'      -- Escape quotes by doubling

-- Booleans
true
false
TRUE                 -- Case insensitive
FALSE

-- Null
NULL
null                 -- Case insensitive

-- Dates (no literal syntax: a quoted ISO value is a string)
'2024-07-18'         -- String; two strings compare as text
CAST('2024-07-18' AS DATE)  -- Date
```

### Comments
```sql
-- This is a single-line comment
/* This is a 
   multi-line comment */
```

Line comments run to the next newline or the end of the expression. Block comments may be nested; an unterminated block comment is a syntax error. Quotes, backticks, brackets and dialect keywords inside comments are comment text, not expression syntax. Comments can appear inside a bracketed IN list or between IN and its opening bracket:

```sql
text /* an apostrophe ' is just comment text */ MATCHES 'é%'
value IN /* list note */ [1, /* ] stays inside the comment */ 7]
```

Comment markers inside string literals or quoted column names remain literal data.

## Data Types

Seaglass supports the following data types:

| Type | Description | Examples |
|------|-------------|----------|
| `Boolean` | True/false values | `true`, `false` |
| `Integer` | 64-bit signed integers | `42`, `-17`, `0` |
| `Float` | 64-bit floating point | `3.14`, `-2.5`, `1.23e-4` |
| `String` | UTF-8 text | `'hello'` |
| `Date` | Calendar date | `CAST('2024-07-18' AS DATE)` |
| `DateTime` | Date with time | `CAST(created_at AS TIMESTAMP)` |
| `Null` | Absence of value | `NULL` |

## Operators

### Arithmetic Operators

```sql
-- Basic arithmetic
price + tax              -- Addition
total - discount         -- Subtraction
quantity * unit_price    -- Multiplication
total / quantity         -- Division
value % 10               -- Modulo (remainder)

-- Compound expressions
(price + tax) * quantity
base_price * (1 + tax_rate)
(revenue - costs) / revenue * 100  -- Profit margin percentage
```

### Comparison Operators

```sql
-- Equality
age = 18
age == 18               -- Alternative syntax
status != 'inactive'    
status <> 'inactive'    -- Alternative syntax

-- Ordering
price < 100
age <= 65
score > 90
rating >= 4.5

-- Cross-column comparisons
actual_price < suggested_price * 0.9
end_date > start_date
```

### Logical Operators

```sql
-- AND operator
age >= 18 AND status = 'active'
price > 0 AND price < 100 AND in_stock = true

-- OR operator
status = 'gold' OR status = 'platinum'
age < 18 OR age > 65

-- NOT operator
NOT is_deleted
NOT (status = 'inactive')

-- Complex combinations
(age >= 18 AND age <= 65) AND (status = 'active' OR status = 'premium')
NOT (price > 100) OR (discount > 0.2)
```

### String Concatenation

```sql
-- Using || operator (both operands must be strings)
first_name || ' ' || last_name
'Customer: ' || CAST(customer_id AS STRING)
address || ', ' || city || ', ' || state || ' ' || zip

-- Building formatted strings
'$' || CAST(ROUND(price, 2) AS STRING)
```

### Operator Precedence

From highest to lowest precedence:
1. Parentheses `()`
2. Unary operators: `-`, `+`
3. Multiplication, Division, Modulo: `*`, `/`, `%`
4. String concatenation: `||`
5. Addition, Subtraction: `+`, `-`
6. Comparison: `=`, `!=`, `<`, `<=`, `>`, `>=`, `LIKE`, `MATCHES`, `IN`, `BETWEEN`, `IS`
7. Logical NOT: `NOT` (`NOT qty = 0` means `NOT (qty = 0)`)
8. Logical AND: `AND`
9. Logical OR: `OR`

## Functions

### String Functions

The shared Polars-backed expression translator currently supports the tested subset below. `SUBSTRING`/`SUBSTR` use SQL-style 1-indexed start positions.

```sql
-- Case conversion
UPPER(name)                     -- 'john' → 'JOHN' (UCASE alias)
ASCII(name)                     -- First character code
CHR(65)                         -- 'A' (CHAR/NCHAR alias)
REPEAT('ab', 3)                 -- 'ababab' (REPLICATE alias)
SPACE(3)                        -- '   '
INITCAP('hello WORLD')          -- 'Hello World'
TRANSLATE('abc', 'ab', 'xy')    -- 'xyc'
LOWER(name)                     -- 'JOHN' → 'john' (LCASE alias)
LOWER(email)                    -- 'John@EXAMPLE.COM' → 'john@example.com'
LEFT(code, 3)                   -- First three characters
RIGHT(code, 2)                  -- Last two characters
REVERSE(code)                   -- Reversed characters
STARTS_WITH(code, 'A')          -- Prefix check
ENDS_WITH(code, 'Z')            -- Suffix check
CONTAINS(code, 'AG')            -- Substring check
INSTR(code, 'AG')               -- Substring position
CHARINDEX('AG', code)           -- SQL Server substring position
LPAD(code, 5, '0')              -- Left pad with zeroes
RPAD(code, 5, '0')              -- Right pad with zeroes

-- Trimming spaces
TRIM(comment)                   -- '  hello  ' → 'hello'
LTRIM(text)                     -- '  hello' → 'hello'
RTRIM(text)                     -- 'hello  ' → 'hello'

-- Length
LENGTH(description)             -- Returns character count
OCTET_LENGTH(description)       -- Returns byte count
BIT_LENGTH(description)         -- Returns bit count
CHAR_LENGTH(description)        -- Alias for LENGTH
LENGTH(TRIM(name))              -- Combine with other functions

-- Substring and splitting
SUBSTRING(phone, 1, 3)          -- Extract area code
SUBSTR(name, 2, 3)              -- 1-indexed substring alias
SPLIT_PART(address, ',', 2)     -- 1-based part after a literal separator
REGEXP_SPLIT_PART(address, '\\s+', 1)

-- Replace
REPLACE(phone, '-', '')         -- Remove dashes
REPLACE(text, 'old', 'new')     -- Replace all occurrences

-- Concatenation
CONCAT(first, ' ', last)        -- Alternative to ||
```

`CONCAT` is the two-argument spelling of `||` in this engine: a null argument
makes the result null (`CONCAT(g, 'x')` on a null `g` is null, and `COALESCE`
is how you give it a default). PostgreSQL's `CONCAT` instead treats null as an
empty string, so a query copied from there can differ on null rows.

`CONCAT_WS(separator, ...values)` joins values with a literal separator and skips null values; a NULL separator makes the result NULL. `POSITION(substring IN text)` returns the 1-based character position, or 0 when absent; the substring may be any string expression, and either null input makes the result null. `SPLIT_PART(text, separator, n)` and `REGEXP_SPLIT_PART(text, pattern, n)` return the positive 1-based part, NULL when the part is out of range or the index is non-positive/null, and NULL for a null input. A literal empty `SPLIT_PART` separator is refused (PostgreSQL errors on it); an empty regex pattern splits into characters, as PostgreSQL does. `SPLIT(text, separator)` and `REGEX_SPLIT(text, pattern)` return list columns; `LIST_JOIN(list, separator[, null_replacement])` joins them back to text, stringifying numeric or temporal list elements; `ARRAY_JOIN` filters nulls unless a replacement is given. CSV sinks cannot publish a list column, so use `SPLIT_PART` or `LIST_JOIN` when the result must be scalar; Parquet/JSON can carry the list directly.

### Numeric Functions

```sql
-- Basic math
ABS(balance)                    -- Absolute value: -10 → 10
GREATEST(a, b, ...)             -- Greatest non-null value
LEAST(a, b, ...)                -- Least non-null value
ROUND(price, 2)                 -- Round to 2 decimals: 3.14159 → 3.14
FLOOR(rating)                   -- Round down: 4.7 → 4
CEIL(rating)                    -- Round up: 4.2 → 5

-- Advanced math
SQRT(value)                     -- Square root
CBRT(value)                     -- Cube root
POWER(base, exponent)           -- Exponentiation: POWER(2, 3) → 8
SIGN(value)                     -- -1, 0, or 1
EXP(value)                      -- e raised to the value
PI()                            -- π
TRUNC(value, 2)                 -- Truncate toward zero
MOD(a, b)                       -- Remainder
DEGREES(radians)                -- Radians to degrees
RADIANS(degrees)                -- Degrees to radians
LOG(base, value)                -- Logarithm in a base
SIN(value), COS(value), TAN(value) -- Trigonometry
SINH(value), COSH(value), TANH(value) -- Hyperbolic
COT(value), SEC(value), CSC(value) -- Reciprocal trig

-- Examples
ROUND(price * 1.08, 2)          -- Add 8% tax and round
ABS(target - actual)            -- Distance from target
CEIL(items / items_per_box)     -- Number of boxes needed
```

`LN(x)` is the natural logarithm, `LOG10(x)` and `LOG(x)` base 10, and `LOG2(x)` base 2; text arguments are trimmed and parsed as floats. `CEILING` runs as an alias for `CEIL`.

### Date/Time Functions

Time-dependent functions require an explicit shell-owned timestamp context via `translate_at(...)`, `execute_at(...)`, `create_engine_at(...)`, or `WasmEngine::new_at(...)`.

```sql
-- Extraction
STRFTIME(created_at, '%Y-%m')   -- Format as 2024-05
STRPTIME('2024-05-15', '%Y-%m-%d') -- Parse a datetime
YEAR(created_at)                -- Extract year: 2024
MONTH(birth_date)               -- Extract month: 1-12
DAY(event_date)                 -- Extract day: 1-31
HOUR(timestamp)                 -- Extract hour: 0-23
MINUTE(timestamp)               -- Extract minute: 0-59
SECOND(timestamp)               -- Extract second: 0-59

-- Current date/time with explicit timestamp context
NOW()                           -- Current timestamp
CURRENT_TIMESTAMP               -- Current timestamp
CURRENT_DATE                    -- Current date

-- Examples
YEAR(NOW()) - YEAR(birth_date)  -- Approximate age
MONTH(order_date) = MONTH(NOW()) -- Orders this month
```

`DATE_ADD(date, days)` adds whole days, `DATE_SUB(date, days)` subtracts them, and `DATE_DIFF(end, start)` returns whole days between two dates; `DATEDIFF('unit', start, end)` accepts day, week, hour, minute, second, millisecond, microsecond, nanosecond, month, quarter, or year; `DATEADD('unit', count, value)` accepts day, week, hour, minute, second, millisecond, microsecond, nanosecond, month, quarter, or year; calendar units accept runtime counts. `TODAY()` runs as an alias for `CURRENT_DATE`.

`DATE`, `MAKE_DATE`, `MAKE_TIMESTAMP`, `TIME`, `CENTURY`, `DECADE`, `MONTHNAME`, `DAYNAME`, `YEAR`, `MONTH`, `DAY`, `HOUR`, `MINUTE`, `SECOND`, `MILLISECOND`, `MICROSECOND`, `NANOSECOND`, `QUARTER`, `WEEK`/`ISOWEEK`, `ISOYEAR`, `DAYOFYEAR`/`DOY`, and `WEEKDAY`/`DAYOFWEEK`/`DOW`/`ISODOW` need a Date or DateTime value; `WEEKDAY` is ISO (Monday=1); `LAST_DAY`/`MONTH_END` and `MONTH_START` return month boundaries; `WEEK_START`/`WEEK_END` return Monday/Sunday; `YEAR_START`/`YEAR_END` return January 1 and December 31; `QUARTER_START`/`QUARTER_END` return the quarter boundaries; `UNIX_TIMESTAMP`/`EPOCH` return epoch seconds; `FROM_UNIXTIME` and `TO_TIMESTAMP` convert epoch seconds to a datetime; `TO_TIMESTAMP(text, format)` parses formatted text; `EXTRACT(part FROM value)`, `DATE_PART('part', value)`, and SQL Server's `DATEPART(part, value)` support year, ISO year, month, week, day, day of week, day of year, hour, minute, second, quarter, and epoch. A CSV date column loads as text and fails with the error "year operation not supported for dtype str", so convert it first: `YEAR(CAST(order_date AS DATE))`, or apply a `ToDate` transformation earlier in the node.

### Aggregate Functions

```sql
-- Basic aggregates
COUNT(*)                        -- Count all rows
COUNT(customer_id)              -- Count non-null values
COUNT(DISTINCT customer_id)     -- Count unique non-null values

SUM(amount)                     -- Total
AVG(price)                      -- Average
MIN(price)                      -- Minimum
MAX(price)                      -- Maximum

-- Statistical
STDDEV(price)                   -- Sample standard deviation
VARIANCE(rating)                -- Sample variance
MEDIAN(age)                     -- Median value
MODE(category)                  -- Most common value

-- Advanced statistical
PERCENTILE(salary, 0.25)        -- First quartile
PERCENTILE(salary, 0.75)        -- Third quartile
QUARTILE(score, 2)              -- Quartile value (0=min, 1=Q1, 2=median, 3=Q3, 4=max)

-- Null handling
COUNT_NULL(email)               -- Count null values
NULL_RATE(phone)                -- Percentage of nulls

-- Correlation
CORR(price, demand)             -- Correlation coefficient
COVAR(x, y)                     -- Covariance
```

`STDDEV_POP` and `VAR_POP` divide by the row count instead of the row count minus one. `COUNT_DISTINCT(x)` is accepted as a function and as the `COUNT(DISTINCT x)` form, including multiple arguments, with partition-window forms; `MODE(x)` returns the most frequent value; `STRING_AGG(x, separator ORDER BY ...)` concatenates non-null text with a literal separator and optional ordering; its window form concatenates the whole partition in the same order. `ARRAY_AGG(x)` collects values into a list, including NULL elements; `DISTINCT` collapses duplicates but keeps one NULL. Use `LIST_JOIN` before a CSV sink. `ARRAY_AGG(x ORDER BY ... LIMIT n)` orders the list and keeps the first n values; the limit must be a literal non-negative integer. `PERCENTILE(x, p)` returns the linear-interpolated quantile for `p` from 0 through 1. `COUNT_NULL(x)` counts nulls and `NULL_RATE(x)` returns their fraction of the rows. `CORR(x, y)` is the Pearson correlation and `COVAR(x, y)` the sample covariance. `QUARTILE(x, q)` returns the linear-interpolated quartile for q 0–4 (0=minimum, 1=Q1, 2=median, 3=Q3, 4=maximum).

### Type Checking Functions

```sql
-- Check data types
IS_DATE(date_string)            -- Valid date format?
IS_DATETIME(timestamp_string)   -- Valid datetime?
IS_BOOLEAN(flag)                -- Boolean value?

-- Validation functions
IS_EMAIL(email)                 -- Valid email format?
IS_PHONE(phone)                 -- Valid US or international phone number?
IS_URL(website)                 -- Valid URL?
IS_UUID(identifier)             -- Valid UUID?
IS_NUMERIC(value)               -- Numeric column or finite numeric text?
IS_ALPHA(value)                 -- Text with letters only?
IS_ALPHANUMERIC(value)          -- Text with letters/digits only?

-- Examples
email NOT LIKE '%@temp%' AND email MATCHES '^[^@]+@[^@]+[.][a-z]{2,}$'  -- Valid non-temporary email
CAST(age_str AS INT) >= 18      -- Adult age; text that is not a whole number becomes NULL
```

These helpers run on the current engine and answer false, not an error, for a value that does not read as the type; `IS_DATETIME` accepts optional fractional seconds and a datetime-typed value. `IS_NUMERIC` additionally requires a finite number, and the text-format helpers answer false for non-text inputs.

A scalar `SELECT` without `FROM` returns one row (`SELECT 1 AS one`). `SELECT *, extra_expr` expands the wildcard and appends the extra projections; ORDER BY ordinals resolve against that expanded list. `QUALIFY <expr>` filters the projected rows after window aliases, but the window expression must be in the SELECT list. `LIMIT n BY expr` keeps at most n projected rows per key combination after ORDER BY; its row count must be a literal. `LATERAL VIEW explode(column) alias AS name` expands a list column; `posexplode` also yields a zero-based position; `FOR UPDATE` / `FOR SHARE` are no-ops in the local engine; `DISTRIBUTE BY` is a no-op in the single-partition local engine; `CLUSTER BY` and `SORT BY` sort globally. `SELECT alias.*` expands an aliased relation; a single unaliased table can use `SELECT table.*`. `SELECT * EXCLUDE (col, ...)` and `SELECT * EXCEPT (col, ...)` remove named columns; `REPLACE (expr AS col)` and `RENAME (col AS new)` transform or rename columns in a bare wildcard projection. `SELECT DISTINCT ON (key) ... ORDER BY ...` keeps the first row per key after sorting, but is refused with GROUP BY/aggregates. `SELECT TOP n ...` and `FETCH FIRST [n] ROWS ONLY` (defaulting to one row) limit the result after ORDER BY, like `LIMIT n`; `TOP n PERCENT` and `FETCH FIRST n PERCENT ROWS ONLY` keep the first `ceil(n% of the rows)` after any `OFFSET`, and `TOP n WITH TIES` / `FETCH FIRST n ROWS WITH TIES` also keep every later row tied with the last kept row on the `ORDER BY` (not with GROUP BY, aggregates, or DISTINCT). 

### Window Functions

```sql
-- Ranking
ROW_NUMBER()                    -- Sequential number
RANK()                          -- Rank with gaps
DENSE_RANK()                    -- Rank without gaps

-- Lead/Lag
LAG(salary, 1)                  -- Previous row's salary
LEAD(salary, 1)                 -- Next row's salary
LAG(price, 1, 0)               -- With default value

-- First/Last
FIRST_VALUE(price)              -- First in window
LAST_VALUE(price)               -- Last in window
NTH_VALUE(score, 3)             -- Third value

-- Cumulative
CUM_SUM(amount)                 -- Running total
CUM_MIN(price)                  -- Running minimum
CUM_MAX(price)                  -- Running maximum
CUM_COUNT()                     -- Running count

-- Examples (typically used with OVER clause in full SQL)
LAG(revenue, 1) / revenue - 1   -- Period-over-period growth
RANK() <= 10                    -- Top 10 filter
```

Window functions take `OVER (PARTITION BY ... ORDER BY ...)` with any number of ordering keys. Ranking (`ROW_NUMBER`, `RANK`, `DENSE_RANK`, `PERCENT_RANK`, `CUME_DIST`, `NTILE`), navigation (`LAG`/`LEAD` with a literal or per-row offset and an optional default), and value functions (`FIRST_VALUE`, `LAST_VALUE`, `NTH_VALUE`, with `IGNORE NULLS`) run over any `ROWS` frame. Aggregates (`SUM`, `COUNT`, `AVG`, `MIN`, `MAX`, `STDDEV`/`VARIANCE` and their `_SAMP`/`_POP` forms, `BOOL_AND`/`BOOL_OR`/`EVERY`) run over the whole partition, as running totals with an `ORDER BY`, and over sliding `ROWS` frames; `SUM`/`COUNT`/`AVG` and the variance family also accept `GROUPS` frames, and `COUNT`/`SUM`/`AVG(DISTINCT ...)` work over partitions and running frames. `RANGE` frames with numeric offsets work for the sum-based aggregates with one numeric ordering key. The [SQL capability inventory](sql-capability-inventory.md) lists the exact rules.

### Pattern Matching Functions

```sql
-- Regex operations
REGEX_MATCH(text, pattern)      -- Boolean: matches pattern?
REGEX_EXTRACT(text, pattern)    -- Extract first match
REGEX_EXTRACT_ALL(text, pattern) -- Extract all matches
REGEX_REPLACE(text, pattern, replacement)
REGEX_SPLIT(text, pattern)      -- Split by pattern

-- Fuzzy matching
FUZZY_MATCH(name1, name2)       -- Fuzzy string matching
SIMILARITY_SCORE(str1, str2)    -- 0-1 similarity score
SOUNDEX(name)                   -- Phonetic encoding
LEVENSHTEIN(str1, str2)         -- Edit distance

-- Examples
REGEX_EXTRACT(email, '@(.+)')   -- Extract domain
REGEX_REPLACE(phone, '[^0-9]', '') -- Keep only digits
SIMILARITY_SCORE(input_address, canonical_address) > 0.8
```

`REGEX_MATCH`/`REGEXP_MATCH`/`REGEXP_LIKE`/`RLIKE`, `REGEXP_INSTR`, `REGEX_EXTRACT`/`REGEXP_EXTRACT`/`REGEXP_SUBSTR`, and `REGEX_REPLACE`/`REGEXP_REPLACE`; reports whether the pattern occurs anywhere in the text; `REGEX_REPLACE(text, pattern, replacement)` replaces every match; `REGEX_EXTRACT(text, pattern)` returns the first whole match; `REGEX_EXTRACT_ALL(text, pattern)` returns a list of all matches (use `LIST_JOIN` before a CSV sink); `REGEX_COUNT(text, pattern)` counts non-overlapping matches; `LIST_LEN(list)` counts a list's values; `ARRAY[...]` builds a list per row; `ARRAY_REPEAT(value, n)` builds a list of repeated values with a non-negative count; `ARRAY_RANGE(start, end[, step])` builds an integer range with a non-zero step; `ARRAY_SUM`, `ARRAY_AVG`, `ARRAY_MEDIAN`, `ARRAY_STD`, `ARRAY_VAR`, `ARRAY_MIN`, and `ARRAY_MAX` aggregate list values; `ARRAY_FIRST`, `ARRAY_LAST`, `ARRAY_SHIFT`, `ARRAY_GATHER`, and `ARRAY_DIFF` alias list helpers; `LIST_TO_ARRAY(list, width)` converts a list to a fixed-width array with a positive width; `ARRAY_TO_LIST(array)` converts it back; `ARRAY_COMPACT`, `ARRAY_REVERSE`, and `ARRAY_SLICE` alias list transforms; `ARRAY_FLATTEN` removes one nesting level; `ARRAY_CONCAT(a, b, ...)` concatenates two or more lists; `ARRAY_APPEND` and `ARRAY_PREPEND` add one value; `ARRAY_INSERT(array, position, value)` inserts at a positive 1-based position; `ARRAY_FILL_NULL`, `ARRAY_REPLACE`, `ARRAY_COUNT`, and `ARRAY_NULL_COUNT` alias list helpers; `ARRAY_REMOVE(array, value)` removes matching values and removes nulls when the value is NULL; `ARRAY_SIZE` and `CARDINALITY` alias list length; `ARRAY_LENGTH`, `ARRAY_GET`, `ARRAY_CONTAINS`, `ARRAY_JOIN`, `ARRAY_SORT`, `ARRAY_DISTINCT`, `ARRAY_POSITION`, `ARRAY_UNION`, `ARRAY_INTERSECT`, and `ARRAY_EXCEPT` alias the list helpers; `LIST_GET(list, n)` returns a positive 1-based value or NULL past the end; `LIST_CONTAINS(list, value)` tests membership; `LIST_SORT(list[, descending])` sorts list values, descending when the literal flag is TRUE; `LIST_HEAD(list, n)`/`LIST_TAIL(list, n)` keep the first/last n values; `LIST_DROP_NULLS(list)` removes null elements; `LIST_SLICE(list, start, length)` takes a positive 1-based start and a non-negative length; `LIST_SUM`/`LIST_MEAN`/`LIST_MIN`/`LIST_MAX` and sample `LIST_MEDIAN`/`LIST_STD`/`LIST_VAR` reduce numeric lists; `LIST_FIRST`/`LIST_LAST` return endpoints, `LIST_ARG_MIN`/`LIST_ARG_MAX` return 1-based positions, and `LIST_UNIQUE` removes duplicates; `LIST_UNION`/`LIST_INTERSECT`/`LIST_DIFFERENCE` combine two lists as sets; `LIST_REVERSE` reverses a list; `LIST_FILL_NULL(list, value)` replaces null elements; `LIST_REPLACE(list, old, new)` replaces matching values; `LIST_COUNT(list, value)` counts matches; `LIST_SYMMETRIC_DIFFERENCE(a, b)` keeps values in only one list; `LIST_SHIFT(list, n)` shifts values and pads with null; `LIST_GATHER_EVERY(list, n[, offset])` takes every nth value; `LIST_NULL_COUNT(list)` counts null elements; `LIST_POSITION(list, value)` returns a one-based position or null; `LIST_GATHER(list, indices)` gathers list values by index; `LIST_DIFF(list, n)` subtracts values n positions apart; `SOUNDEX(text)` returns the standard four-character Soundex code, or NULL when the text has no ASCII letters. `LEVENSHTEIN(left, right)` returns the character-level edit distance, or NULL when either input is NULL or not text. `SIMILARITY_SCORE(left, right)` returns `1 - distance / longest length` (1 for identical or both-empty text, 0 for one empty side), or NULL on the same inputs. `FUZZY_MATCH(left, right)` is true when that score is at least 0.8, false for null or non-text inputs, and true for two empty strings. `REGEX_SPLIT` returns a list of string pieces. The `MATCHES` operator remains the whole-value regular-expression test; `RegexExtract` and `RegexReplace` transformations handle whole columns ([regex.md](regex.md)).

## CASE Expressions

### Simple CASE

Compares a single expression against multiple values:

```sql
-- Basic usage
CASE status
  WHEN 'active' THEN 1
  WHEN 'inactive' THEN 0
  ELSE -1
END

-- Multiple conditions
CASE customer_tier
  WHEN 'platinum' THEN 0.20  -- 20% discount
  WHEN 'gold' THEN 0.15
  WHEN 'silver' THEN 0.10
  WHEN 'bronze' THEN 0.05
  ELSE 0.00
END

-- With expressions
CASE UPPER(TRIM(country))
  WHEN 'US' THEN 'United States'
  WHEN 'UK' THEN 'United Kingdom'
  WHEN 'CA' THEN 'Canada'
  ELSE country
END
```

### Searched CASE

Evaluates multiple boolean conditions:

```sql
-- Basic usage
CASE
  WHEN age < 18 THEN 'minor'
  WHEN age >= 65 THEN 'senior'
  ELSE 'adult'
END

-- Complex conditions
CASE
  WHEN total_purchases > 10000 AND years_member > 5 THEN 'vip'
  WHEN total_purchases > 5000 OR years_member > 3 THEN 'preferred'
  WHEN total_purchases > 1000 THEN 'regular'
  ELSE 'new'
END

-- Multiple column logic
CASE
  WHEN status = 'active' AND last_login_days < 7 THEN 'engaged'
  WHEN status = 'active' AND last_login_days < 30 THEN 'active'
  WHEN status = 'active' THEN 'dormant'
  ELSE 'inactive'
END
```

### Nested CASE

CASE expressions can be nested for complex logic:

```sql
-- Region-specific business rules
CASE region
  WHEN 'US' THEN
    CASE state
      WHEN 'CA' THEN price * 1.0725  -- California tax
      WHEN 'NY' THEN price * 1.08    -- New York tax
      ELSE price * 1.06               -- Default US tax
    END
  WHEN 'EU' THEN
    CASE country
      WHEN 'DE' THEN price * 1.19     -- German VAT
      WHEN 'FR' THEN price * 1.20     -- French VAT
      ELSE price * 1.21               -- Default EU VAT
    END
  ELSE price                          -- No tax
END

-- Multi-level categorization
CASE
  WHEN revenue > 1000000 THEN
    CASE
      WHEN growth_rate > 0.5 THEN 'star'
      WHEN growth_rate > 0.2 THEN 'high-potential'
      ELSE 'established'
    END
  WHEN revenue > 100000 THEN
    CASE
      WHEN growth_rate > 0.3 THEN 'emerging'
      ELSE 'stable'
    END
  ELSE 'small'
END
```

## Pattern Matching

### LIKE Operator

SQL-style pattern matching with wildcards:

```sql
-- % matches any sequence of characters
email LIKE '%@gmail.com'        -- Gmail addresses
name LIKE 'John%'               -- Names starting with John
code LIKE '%_2023'              -- Codes ending with _2023

-- _ matches exactly one character
code LIKE 'ABC_123'             -- ABCD123, ABCE123, etc.
phone LIKE '555-___-____'       -- Specific phone format

-- LIKE is case-sensitive; lowercase the value for a case-insensitive search
LOWER(name) LIKE '%smith%'      -- Case-insensitive search

-- NOT LIKE
email NOT LIKE '%@temporary%'   -- Exclude temporary emails
```

### MATCHES Operator

Regular expression pattern matching. The pattern must match the **whole value** (the engine
anchors it), so `name MATCHES 'A'` accepts only a value that is exactly `A`; write
`name MATCHES '.*A.*'` to find `A` inside a longer value. The `^` and `$` in the examples
below are therefore optional, and a prefix pattern needs `.*` after it (`'^A.*$'`, or just
`'A.*'`):

```sql
-- Email validation
email MATCHES '^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$'

-- Phone number formats
phone MATCHES '^\+?1?\d{10}$'   -- US phone with optional +1
phone MATCHES '^\(\d{3}\) \d{3}-\d{4}$'  -- (555) 123-4567

-- Credit card patterns
card_number MATCHES '^4\d{15}$' -- Visa (starts with 4)
card_number MATCHES '^5[1-5]\d{14}$' -- Mastercard

-- Complex patterns
-- URL with protocol
url MATCHES '^https?://[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}(/.*)?$'

-- IP address
ip_address MATCHES '^\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}$'

-- NOT MATCHES
password NOT MATCHES '^[0-9]+$' -- Not all digits
```

### IN Operator

Check if value exists in a list:

```sql
-- Simple IN
status IN ('active', 'pending', 'approved')
age IN (13, 14, 15, 16, 17)    -- Teenage years
grade IN ('A', 'B')             -- Passing grades

-- NOT IN
status NOT IN ('deleted', 'banned', 'suspended')
country NOT IN ('US', 'CA', 'MX')  -- Not North America

-- With expressions
UPPER(status) IN ('ACTIVE', 'PENDING')
YEAR(created_date) IN (2022, 2023, 2024)

-- Complex usage
CASE
  WHEN department IN ('Sales', 'Marketing') THEN 'Revenue'
  WHEN department IN ('IT', 'Engineering') THEN 'Technology'
  WHEN department IN ('HR', 'Finance') THEN 'Operations'
  ELSE 'Other'
END
```

### BETWEEN Operator

Check if value is within a range (inclusive):

```sql
-- Numeric ranges
age BETWEEN 18 AND 65           -- Working age
price BETWEEN 10.00 AND 99.99   -- Mid-range pricing
score BETWEEN 0 AND 100         -- Valid percentage

-- Date ranges
order_date BETWEEN '2024-01-01' AND '2024-12-31'  -- Text column of ISO dates: compared as text
CAST(order_date AS DATE) BETWEEN CAST('2024-01-01' AS DATE) AND CURRENT_DATE  -- Compared as dates, up to today

-- NOT BETWEEN
temperature NOT BETWEEN -40 AND 140  -- Abnormal reading

-- With expressions
total_amount BETWEEN min_order AND max_order
YEAR(birth_date) BETWEEN 1980 AND 2000  -- Millennials

-- Complex usage
CASE
  WHEN age BETWEEN 0 AND 12 THEN 'child'
  WHEN age BETWEEN 13 AND 17 THEN 'teen'
  WHEN age BETWEEN 18 AND 24 THEN 'young_adult'
  WHEN age BETWEEN 25 AND 64 THEN 'adult'
  ELSE 'senior'
END
```

## NULL Handling

### IS NULL / IS NOT NULL

```sql
-- Check for NULL
email IS NULL                   -- Missing email
phone IS NOT NULL              -- Has phone number

-- In conditions
CASE
  WHEN email IS NULL THEN 'No contact'
  WHEN phone IS NULL THEN 'Email only'
  ELSE 'Full contact'
END

-- Combining with other conditions
email IS NOT NULL AND email MATCHES '^[^@]+@[^@]+[.][a-z]{2,}$'
price IS NULL OR price <= 0
```

### COALESCE Function

Returns the first non-NULL value:

```sql
-- Basic usage
COALESCE(email, 'no-email@example.com')
COALESCE(nickname, first_name, 'Guest')

-- With calculations
COALESCE(discount_price, regular_price * 0.9, 10.00)

-- Building addresses
COALESCE(
  shipping_address,
  billing_address,
  'No address on file'
)

-- Complex default logic
COALESCE(
  user_timezone,
  CASE country
    WHEN 'US' THEN 'America/New_York'
    WHEN 'UK' THEN 'Europe/London'
    ELSE 'UTC'
  END
)
```

Like `CASE`, `COALESCE` unifies argument types before choosing a value: a string argument makes the result a string, numeric/boolean and Date/Datetime families promote, and a temporal value mixed with a number uses the numeric representation (a `DATE` becomes its day count). Unsupported combinations fail closed with a type error.

### NULLIF Function

`NULLIF(a, b)` returns NULL if two values are equal, otherwise the first value; a NULL input or comparison returns the first value. The `CASE` form below is equivalent:

```sql
-- Basic usage
CASE WHEN status = 'unknown' THEN NULL ELSE status END  -- NULL if status is 'unknown'
CASE WHEN age = 0 THEN NULL ELSE age END                 -- NULL if age is 0

-- Avoiding division by zero
total / CASE WHEN count = 0 THEN NULL ELSE count END     -- NULL instead of an error

-- Cleaning data
CASE WHEN TRIM(comment) = '' THEN NULL ELSE TRIM(comment) END  -- NULL if empty string
CASE WHEN LOWER(response) = 'n/a' THEN NULL ELSE response END  -- NULL if N/A

-- In calculations
AVG(CASE WHEN rating = 0 THEN NULL ELSE rating END)      -- Exclude zero ratings
```

### IF / IIF Functions

`IF(condition, true_value, false_value)` and its alias `IIF` select a branch; `IFNULL(value, fallback)` and `NVL` choose the first non-null argument. They run on the current engine and are equivalent to the `CASE`/`COALESCE` forms shown below:

```sql
-- IF / IIF
CASE WHEN age >= 18 THEN 'Adult' ELSE 'Minor' END

-- IFNULL / NVL
COALESCE(email, 'No email')
COALESCE(phone, 'No phone')

-- Combining with other logic
COALESCE(
  CASE
    WHEN score >= 90 THEN 'A'
    WHEN score >= 80 THEN 'B'
    ELSE NULL
  END,
  'No grade'
)
```

## Type Conversion

### Explicit Conversion with CAST

`CAST(value AS type)` is the conversion the current engine runs. The target types are `INT`/`INTEGER`, `FLOAT`/`DOUBLE`, `STRING`/`VARCHAR`, `BOOLEAN`, `DATE`, and `TIMESTAMP`. Numeric, boolean, and text values cast to `BOOLEAN`; text uses the `ToBoolean` default spellings and an unknown spelling becomes NULL, while date/datetime values are refused.

```sql
CAST(age_string AS INT)         -- '42' → 42; text that is not a whole number becomes NULL
CAST(price AS INT)              -- 10.5 → 10 (truncates)
CAST(quantity AS FLOAT)         -- 3 → 3.0
CAST(order_id AS STRING)        -- 3 → '3'
CAST(active AS INT)             -- true → 1
CAST(order_date AS DATE)        -- '2024-07-18' → date; text that is not a date fails the run
CAST(created_at AS TIMESTAMP)   -- '2024-07-18' → 2024-07-18 00:00:00
```

A `CAST` to `DATE` takes no format: `CAST(order_date AS DATE FORMAT 'MM/DD/YYYY')` is refused instead of being read with a different layout. The cast works out the layout from the text itself: `YYYY-MM-DD`, slashed `YYYY/MM/DD`, dotted `YYYY.MM.DD`, and day-first `DD/MM/YYYY`, `DD-MM-YYYY`, or `DD.MM.YYYY`. When the first component is not a four-digit year, the value reads day-first: `01/02/2024` is 1 February, while `2024/01/02` is 2 January. A month-first `03/25/2024` therefore fails with "Invalid date format". A `CAST` to `DATETIME`/`TIMESTAMP` follows the same date layouts, accepts a space or `T` between the date and time, allows the seconds to be omitted (they become zero), and truncates fractional seconds beyond microseconds. Typed literals such as `TIMESTAMP '2024-01-15 10:30:00.123'` use the same datetime parser and accept fractional seconds. A date-only value becomes midnight. Typed `DATE '...'` and `TIMESTAMP '...'` literals remain strict ISO text, not the inferred layouts. When the text is month-first, convert it first with the `ParseDate` transformation and an explicit `format`, for example `%m/%d/%Y`.

`TO_INT`, `TO_FLOAT`/`TO_NUMBER`, and `TO_STRING` cast to the corresponding type; `TO_DATE` and `TO_DATETIME` use the same inferred layouts as `CAST`, or an optional explicit format; `TO_BOOLEAN` parses the same default spellings as `CAST(... AS BOOLEAN)`. The `ToInt`, `ToFloat`, `ToString`, `ToDate`, `ToDateTime`, and `ToBoolean` transformations convert whole columns.

### Safe Conversion

`TRY_CAST` returns NULL instead of failing when a value cannot be converted, including date/datetime parsing (the temporal forms use the ISO `%Y-%m-%d` and `%Y-%m-%d %H:%M:%S` layouts). A `CAST` to `INT` or `FLOAT` already yields NULL for text that does not parse, so `CAST(postal_code AS INT) IS NOT NULL` selects the numeric values. A `CAST` to `DATE` fails the run on text that is not a date, even inside a `CASE` that tests `IS_DATE` first, because every branch is evaluated for every row. Use `IS_DATE(value)` to find such values and convert the column with the `ToDate` transformation once it is clean, or use `TRY_CAST`.

```sql
CAST(postal_code AS INT) IS NOT NULL   -- Numeric postal codes only
IS_DATE(date_string)                   -- false, not an error, for text that is not a date
```

### Implicit Conversion

There is no implicit conversion between text, numbers, and dates.

```sql
'10' + 5                        -- error: Operator + requires numeric operands
age > '18'                      -- error: Cannot compare Integer with String
CAST(age_string AS INT) > 18    -- Explicit conversion

-- Two strings compare as text, which orders ISO dates correctly
created_date > '2024-01-01'                                 -- Text column of ISO dates
CAST(created_date AS DATE) > CAST('2024-01-01' AS DATE)     -- Compared as dates
```

## Advanced Examples

Several examples in this section and in [Common Patterns](#common-patterns) use helper names or syntax the current engine does not implement (for example `DATEDIFF`, `DAYOFWEEK`, or window ORDER BY/frames). They show the intended language, not what runs today; check a helper against the executable list in [sql-capability-inventory.md](sql-capability-inventory.md) before relying on it.

### Customer Segmentation

```sql
-- Multi-factor customer segmentation
CASE
  WHEN total_lifetime_value > 100000 
    AND order_count > 100 
    AND DATEDIFF(NOW(), last_order_date, 'day') < 30 
  THEN 'VIP Active'
  
  WHEN total_lifetime_value > 100000 
    AND DATEDIFF(NOW(), last_order_date, 'day') > 90 
  THEN 'VIP At Risk'
  
  WHEN total_lifetime_value > 50000 
    AND order_frequency > 0.5 
  THEN 'High Value'
  
  WHEN order_count = 1 
    AND DATEDIFF(NOW(), first_order_date, 'day') < 30 
  THEN 'New Customer'
  
  WHEN DATEDIFF(NOW(), last_order_date, 'day') > 365 
  THEN 'Churned'
  
  ELSE 'Regular'
END
```

### Dynamic Pricing Logic

```sql
-- Complex pricing with multiple factors
ROUND(
  base_price * 
  -- Customer tier discount
  CASE customer_tier
    WHEN 'platinum' THEN 0.80  -- 20% off
    WHEN 'gold' THEN 0.90      -- 10% off
    WHEN 'silver' THEN 0.95    -- 5% off
    ELSE 1.00
  END *
  -- Quantity discount
  CASE
    WHEN quantity >= 100 THEN 0.85
    WHEN quantity >= 50 THEN 0.90
    WHEN quantity >= 20 THEN 0.95
    ELSE 1.00
  END *
  -- Seasonal adjustment
  CASE
    WHEN MONTH(CURRENT_DATE) IN (11, 12) THEN 1.15  -- Holiday premium
    WHEN MONTH(CURRENT_DATE) IN (1, 2) THEN 0.90    -- Winter clearance
    ELSE 1.00
  END *
  -- Regional pricing
  CASE region
    WHEN 'premium_market' THEN 1.20
    WHEN 'standard_market' THEN 1.00
    WHEN 'discount_market' THEN 0.85
    ELSE 1.00
  END,
  2  -- Round to 2 decimal places
)
```

### Data Quality Scoring

```sql
-- Comprehensive data quality score (0-100)
ROUND(
  -- Email quality (25 points)
  CASE
    WHEN email IS NULL THEN 0
    WHEN NOT IS_EMAIL(email) THEN 5
    WHEN email LIKE '%@temp%' OR email LIKE '%@test%' THEN 10
    WHEN email_verified = true THEN 25
    ELSE 15
  END +
  
  -- Phone quality (25 points)
  CASE
    WHEN phone IS NULL THEN 0
    WHEN NOT REGEX_MATCH(phone, '^\+?[\d\s\-\(\)]+$') THEN 5
    WHEN LENGTH(REGEX_REPLACE(phone, '[^\d]', '')) < 10 THEN 10
    WHEN phone_verified = true THEN 25
    ELSE 15
  END +
  
  -- Address quality (25 points)
  CASE
    WHEN address IS NULL OR city IS NULL OR postal_code IS NULL THEN 0
    WHEN country IS NULL THEN 10
    WHEN address_verified = true THEN 25
    ELSE 15
  END +
  
  -- Recency (25 points)
  CASE
    WHEN last_updated IS NULL THEN 0
    WHEN DATEDIFF(NOW(), last_updated, 'day') <= 30 THEN 25
    WHEN DATEDIFF(NOW(), last_updated, 'day') <= 90 THEN 20
    WHEN DATEDIFF(NOW(), last_updated, 'day') <= 180 THEN 15
    WHEN DATEDIFF(NOW(), last_updated, 'day') <= 365 THEN 10
    ELSE 5
  END,
  0  -- Round to whole number
)
```

### Fraud Detection Score

```sql
-- Multi-signal fraud risk scoring
CASE
  -- Critical risk factors (immediate flag)
  WHEN ip_country != billing_country 
    AND billing_country != shipping_country 
    AND order_amount > avg_order_value * 5 
  THEN 100
  
  -- High risk combinations
  WHEN (
    (email LIKE '%temp%' OR email LIKE '%disposable%') +
    (is_new_customer = true) +
    (order_amount > avg_order_value * 3) +
    (shipping_method = 'express') +
    (billing_zip != shipping_zip) +
    (HOUR(order_time) NOT BETWEEN 6 AND 23)
  ) >= 4 THEN 80
  
  -- Medium risk
  WHEN (
    (failed_payment_attempts > 2) +
    (device_fingerprint_changed = true) +
    (multiple_cards_used = true) +
    (order_velocity > normal_velocity * 2)
  ) >= 2 THEN 50
  
  -- Low risk but monitor
  WHEN (
    (is_weekend = true) +
    (is_holiday = true) +
    (order_amount > avg_order_value * 2)
  ) >= 2 THEN 25
  
  -- Trusted customer
  WHEN customer_tenure_days > 365 
    AND total_successful_orders > 10 
    AND chargebacks = 0 
  THEN 0
  
  ELSE 10
END
```

### Smart Address Formatting

```sql
-- International address formatting
CASE country_code
  WHEN 'US' THEN
    CONCAT_WS(', ',
      CONCAT(street_number, ' ', street_name),
      CASE WHEN apt_suite IS NOT NULL THEN CONCAT('Apt ', apt_suite) ELSE NULL END,
      city,
      CONCAT(state, ' ', zipcode)
    )
  
  WHEN 'UK' THEN
    CONCAT_WS(', ',
      CASE WHEN flat_number IS NOT NULL THEN CONCAT('Flat ', flat_number) ELSE NULL END,
      CONCAT(building_number, ' ', street_name),
      city,
      postcode
    )
  
  WHEN 'JP' THEN
    -- Japanese format (reversed)
    CONCAT(
      postal_code, ' ',
      prefecture, 
      city,
      ward,
      CONCAT(chome, '-', banchi, '-', go),
      CASE WHEN building_name IS NOT NULL THEN CONCAT(' ', building_name) ELSE '' END
    )
  
  ELSE
    -- Generic international format
    CONCAT_WS(', ',
      street_address,
      city,
      state_province,
      postal_code,
      country
    )
END
```

## Best Practices

### 1. Use Clear, Descriptive Logic

```sql
-- Bad: Magic numbers
CASE WHEN status = 1 THEN price * 0.9 ELSE price END

-- Good: Self-documenting
CASE 
  WHEN status = 'premium_member' THEN price * 0.9  -- 10% member discount
  ELSE price 
END
```

### 2. Handle NULL Values Explicitly

```sql
-- Bad: Might return unexpected NULL
UPPER(name) = 'JOHN'

-- Good: NULL-safe comparison
name IS NOT NULL AND UPPER(name) = 'JOHN'

-- Better: Use COALESCE
UPPER(COALESCE(name, '')) = 'JOHN'
```

### 3. Optimize Complex Conditions

```sql
-- Bad: Redundant checks
CASE
  WHEN age >= 0 AND age < 18 THEN 'minor'
  WHEN age >= 18 AND age < 65 THEN 'adult'
  WHEN age >= 65 AND age < 200 THEN 'senior'
END

-- Good: Simpler logic
CASE
  WHEN age < 18 THEN 'minor'
  WHEN age < 65 THEN 'adult'
  ELSE 'senior'
END
```

### 4. Use Type-Safe Comparisons

```sql
-- Bad: Implicit conversion (an error)
age > '18'

-- Good: Explicit types
age > 18

-- Better: Convert text explicitly (text that is not a whole number becomes NULL)
CAST(age_string AS INT) > 18
```

### 5. Break Down Complex Expressions

```sql
-- Bad: Hard to read and maintain
CASE WHEN (a > 10 AND b < 5) OR (c = 'X' AND d != 'Y') OR (e IS NULL AND f > 0) THEN ...

-- Good: Structured for clarity
CASE
  WHEN a > 10 AND b < 5 THEN 'condition_1'
  WHEN c = 'X' AND d != 'Y' THEN 'condition_2'
  WHEN e IS NULL AND f > 0 THEN 'condition_3'
  ELSE 'default'
END
```

## Common Patterns

These patterns use some of the same helpers and syntax; see the note at the start of [Advanced Examples](#advanced-examples).

### Email Validation and Categorization

```sql
-- Comprehensive email handling
CASE
  WHEN email IS NULL OR TRIM(email) = '' THEN 'missing'
  WHEN NOT IS_EMAIL(email) THEN 'invalid'
  WHEN email LIKE '%@temp-mail%' OR email LIKE '%@guerrillamail%' THEN 'temporary'
  WHEN email LIKE '%@gmail.com' OR email LIKE '%@yahoo.com' THEN 'personal'
  WHEN email MATCHES '^[^@]+@[^@]+\.[^@]+\.[^@]+$' THEN 'corporate'
  ELSE 'other'
END
```

### Phone Number Standardization

```sql
-- Clean and standardize phone numbers
CASE
  WHEN phone IS NULL THEN NULL
  WHEN REGEX_MATCH(phone, '^\+1\d{10}$') THEN phone  -- Already formatted
  WHEN REGEX_MATCH(phone, '^\d{10}$') THEN CONCAT('+1', phone)  -- Add country code
  WHEN REGEX_MATCH(phone, '^\d{3}-\d{3}-\d{4}$') THEN 
    CONCAT('+1', REGEX_REPLACE(phone, '-', ''))  -- Remove dashes and add code
  ELSE REGEX_REPLACE(phone, '[^\d+]', '')  -- Keep only digits and +
END
```

### Age Group Classification

```sql
-- Standard demographic age groups
CASE
  WHEN age < 13 THEN 'child'
  WHEN age BETWEEN 13 AND 17 THEN 'teen'
  WHEN age BETWEEN 18 AND 24 THEN 'young_adult'
  WHEN age BETWEEN 25 AND 34 THEN 'adult_25_34'
  WHEN age BETWEEN 35 AND 44 THEN 'adult_35_44'
  WHEN age BETWEEN 45 AND 54 THEN 'adult_45_54'
  WHEN age BETWEEN 55 AND 64 THEN 'adult_55_64'
  WHEN age >= 65 THEN 'senior'
  ELSE 'unknown'
END
```

### Business Hours Detection

```sql
-- Check if timestamp is during business hours
CASE
  WHEN DAYOFWEEK(timestamp) IN (1, 7) THEN false  -- Weekend
  WHEN HOUR(timestamp) < 9 OR HOUR(timestamp) >= 17 THEN false  -- Outside 9-5
  WHEN holiday_calendar = true THEN false  -- Holiday
  ELSE true
END
```

### Currency Formatting

```sql
-- Format currency with symbol
CASE currency_code
  WHEN 'USD' THEN CONCAT('$', ROUND(amount, 2))
  WHEN 'EUR' THEN CONCAT('€', ROUND(amount, 2))
  WHEN 'GBP' THEN CONCAT('£', ROUND(amount, 2))
  WHEN 'JPY' THEN CONCAT('¥', ROUND(amount, 0))  -- No decimals for Yen
  ELSE CONCAT(currency_code, ' ', ROUND(amount, 2))
END
```

### Percentage Calculation with Safety

```sql
-- Safe percentage calculation
CASE
  WHEN total = 0 OR total IS NULL THEN 0
  ELSE ROUND(partial / total * 100, 2)
END
```

### Status Progression Logic

```sql
-- Order status progression
CASE current_status
  WHEN 'pending' THEN
    CASE 
      WHEN payment_confirmed THEN 'processing'
      ELSE 'pending'
    END
  WHEN 'processing' THEN
    CASE
      WHEN items_packed THEN 'ready_to_ship'
      ELSE 'processing'
    END
  WHEN 'ready_to_ship' THEN
    CASE
      WHEN tracking_number IS NOT NULL THEN 'shipped'
      ELSE 'ready_to_ship'
    END
  WHEN 'shipped' THEN
    CASE
      WHEN delivery_confirmed THEN 'delivered'
      ELSE 'shipped'
    END
  ELSE current_status
END
```

## Error Handling and Debugging

### Common Errors and Solutions

1. **Type Mismatch**
   ```sql
   -- Error: Comparing string to number
   age = '18'
   
   -- Fix: Use consistent types
   age = 18
   ```

2. **NULL Propagation**
   ```sql
   -- Error: Returns NULL if name is NULL
   UPPER(name) = 'JOHN'
   
   -- Fix: Handle NULL explicitly
   name IS NOT NULL AND UPPER(name) = 'JOHN'
   ```

3. **Division by Zero**
   ```sql
   -- Error: Division by zero
   total / count
   
   -- Fix: Safe division
   total / NULLIF(count, 0)
   ```

4. **Invalid Regular Expression**
   ```sql
   -- Error: Unescaped special characters
   email MATCHES '.+@.+..+'
   
   -- Fix: Properly escaped
   email MATCHES '.+@.+\..+'
   ```

### Debugging Techniques

1. **Break Down Complex Expressions**
   ```sql
   -- Instead of one complex expression, use CASE to debug parts
   CASE
     WHEN email IS NULL THEN 'Step 1: NULL email'
     WHEN NOT IS_EMAIL(email) THEN 'Step 2: Invalid format'
     WHEN email_verified = false THEN 'Step 3: Not verified'
     ELSE 'Valid and verified'
   END
   ```

2. **Use Intermediate Calculations**
   ```sql
   -- Debug by exposing intermediate values
   CONCAT(
     'Base: ', base_price,
     ' | Discount: ', discount_rate,
     ' | Final: ', base_price * (1 - discount_rate)
   )
   ```

3. **Type Inspection**
   ```sql
   -- Check what type a value is
   CASE
     WHEN value IS NULL THEN 'NULL'
     WHEN IS_NUMERIC(value) THEN 'Numeric'
     WHEN IS_DATE(value) THEN 'Date'
     ELSE 'String'
   END
   ```

## Performance Considerations

1. **Use Indexed Columns in Conditions**
   - Place indexed columns on the left side of comparisons
   - Avoid functions on indexed columns in WHERE conditions

2. **Short-Circuit Evaluation**
   - Put most selective conditions first in AND chains
   - Put least selective conditions first in OR chains

3. **Minimize Function Calls**
   ```sql
   -- Less efficient: Function called multiple times
   CASE
     WHEN UPPER(status) = 'ACTIVE' THEN 1
     WHEN UPPER(status) = 'PENDING' THEN 2
   END
   
   -- More efficient: Function called once
   CASE UPPER(status)
     WHEN 'ACTIVE' THEN 1
     WHEN 'PENDING' THEN 2
   END
   ```

4. **Avoid Complex Regex When Possible**
   ```sql
   -- Use LIKE for simple patterns
   email LIKE '%@gmail.com'  -- Faster
   
   -- Instead of
   email MATCHES '.*@gmail\.com$'  -- Slower
   ```

## Conclusion

The Seaglass Expression Language provides a powerful, SQL-like syntax for data transformation and validation. Its comprehensive function library, strong type system, and familiar syntax make it ideal for both simple field mappings and complex business logic.

Key takeaways:
- Expressions can reference any column in your dataset
- NULL handling is explicit and safe
- Pattern matching supports both SQL LIKE and regex
- CASE expressions enable complex conditional logic
- The function library covers string, numeric, date, and statistical operations
- Type conversion is flexible with safe options available

For the most up-to-date information and additional examples, refer to the Seaglass documentation and your specific version's release notes.