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

For columns with special characters or spaces, use backticks:
```sql
`customer name` = 'John Doe'
`price (USD)` > 100
```

### Literals
The language supports various literal types:

```sql
-- Numbers
42                    -- Integer
3.14                  -- Float
-17                   -- Negative integer
1.23e-4              -- Scientific notation

-- Strings (single or double quotes)
'Hello, World!'
"Another string"
'It''s escaped'      -- Escape quotes by doubling

-- Booleans
true
false
TRUE                 -- Case insensitive
FALSE

-- Null
NULL
null                 -- Case insensitive

-- Dates
'2024-07-18'         -- ISO date format
'2024-07-18T10:30:00' -- ISO datetime format
```

### Comments
```sql
-- This is a single-line comment
/* This is a 
   multi-line comment */
```

## Data Types

Seaglass supports the following data types:

| Type | Description | Examples |
|------|-------------|----------|
| `Boolean` | True/false values | `true`, `false` |
| `Integer` | 64-bit signed integers | `42`, `-17`, `0` |
| `Float` | 64-bit floating point | `3.14`, `-2.5`, `1.23e-4` |
| `String` | UTF-8 text | `'hello'`, `"world"` |
| `Date` | Calendar date | `'2024-07-18'` |
| `DateTime` | Date with time | `'2024-07-18T10:30:00'` |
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
-- Using || operator
first_name || ' ' || last_name
'Customer: ' || customer_id
address || ', ' || city || ', ' || state || ' ' || zip

-- Building formatted strings
'$' || ROUND(price, 2)
```

### Operator Precedence

From highest to lowest precedence:
1. Parentheses `()`
2. Unary operators: `-`, `+`, `NOT`
3. Multiplication, Division, Modulo: `*`, `/`, `%`
4. Addition, Subtraction: `+`, `-`
5. String concatenation: `||`
6. Comparison: `=`, `!=`, `<`, `<=`, `>`, `>=`, `LIKE`, `MATCHES`, `IN`, `BETWEEN`, `IS`
7. Logical NOT: `NOT`
8. Logical AND: `AND`
9. Logical OR: `OR`

## Functions

### String Functions

The shared Polars-backed expression translator currently supports the tested subset below. `SUBSTRING`/`SUBSTR` use SQL-style 1-indexed start positions.

```sql
-- Case conversion
UPPER(name)                     -- 'john' → 'JOHN'
LOWER(email)                    -- 'John@EXAMPLE.COM' → 'john@example.com'

-- Trimming spaces
TRIM(comment)                   -- '  hello  ' → 'hello'
LTRIM(text)                     -- '  hello' → 'hello'
RTRIM(text)                     -- 'hello  ' → 'hello'

-- Length
LENGTH(description)             -- Returns character count
CHAR_LENGTH(description)        -- Alias for LENGTH
LENGTH(TRIM(name))              -- Combine with other functions

-- Substring
SUBSTRING(phone, 1, 3)          -- Extract area code
SUBSTR(name, 2, 3)              -- 1-indexed substring alias

-- Replace
REPLACE(phone, '-', '')         -- Remove dashes
REPLACE(text, 'old', 'new')     -- Replace all occurrences

-- Concatenation
CONCAT(first, ' ', last)        -- Alternative to ||
```

Registry-only/planned string helpers such as `SPLIT`, `CONCAT_WS`, and `POSITION` must not be documented as shared-engine executable support until translator tests exist.

### Numeric Functions

```sql
-- Basic math
ABS(balance)                    -- Absolute value: -10 → 10
ROUND(price, 2)                 -- Round to 2 decimals: 3.14159 → 3.14
FLOOR(rating)                   -- Round down: 4.7 → 4
CEIL(rating)                    -- Round up: 4.2 → 5

-- Advanced math
SQRT(value)                     -- Square root
POWER(base, exponent)           -- Exponentiation: POWER(2, 3) → 8

-- Examples
ROUND(price * 1.08, 2)          -- Add 8% tax and round
ABS(target - actual)            -- Distance from target
CEIL(items / items_per_box)     -- Number of boxes needed
```

`LOG`, `LN`, `LOG10`, `LOG2`, and `CEILING` are registry-only/planned for the shared engine and currently fail closed with explicit diagnostics.

### Date/Time Functions

Time-dependent functions require an explicit shell-owned timestamp context via `translate_at(...)`, `execute_at(...)`, `create_engine_at(...)`, or `WasmEngine::new_at(...)`.

```sql
-- Extraction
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

`TODAY`, `DATE_ADD`, and `DATE_DIFF` are registry-only/planned for the shared engine until executable translator tests exist.
### Aggregate Functions

```sql
-- Basic aggregates
COUNT()                         -- Count all rows
COUNT(customer_id)              -- Count non-null values
COUNT_DISTINCT(customer_id)     -- Count unique values

SUM(amount)                     -- Total
AVG(price)                      -- Average
MIN(price)                      -- Minimum
MAX(price)                      -- Maximum

-- Statistical
STDDEV(price)                   -- Standard deviation
VARIANCE(rating)                -- Variance
MEDIAN(age)                     -- Median value
MODE(category)                  -- Most common value

-- Advanced statistical
PERCENTILE(salary, 0.25)        -- First quartile
PERCENTILE(salary, 0.75)        -- Third quartile
QUARTILE(score)                 -- Quartile assignment

-- Null handling
COUNT_NULL(email)               -- Count null values
NULL_RATE(phone)                -- Percentage of nulls

-- Correlation
CORR(price, demand)             -- Correlation coefficient
COVAR(x, y)                     -- Covariance
```

### Type Checking Functions

```sql
-- Check data types
IS_NUMERIC(value)               -- Can be converted to number?
IS_DATE(date_string)            -- Valid date format?
IS_DATETIME(timestamp_string)   -- Valid datetime?
IS_BOOLEAN(flag)                -- Boolean value?

-- Validation functions
IS_EMAIL(email)                 -- Valid email format?
IS_PHONE(phone)                 -- Valid phone number?
IS_URL(website)                 -- Valid URL?
IS_UUID(identifier)             -- Valid UUID?

-- Character type checks
IS_ALPHA(code)                  -- Letters only?
IS_ALPHANUMERIC(id)            -- Letters and numbers only?

-- Examples
IS_EMAIL(email) AND email NOT LIKE '%@temp%'  -- Valid non-temporary email
IS_NUMERIC(age_str) AND TO_INT(age_str) >= 18 -- Valid adult age
```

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

-- Case sensitivity (implementation dependent)
LOWER(name) LIKE '%smith%'      -- Case-insensitive search

-- NOT LIKE
email NOT LIKE '%@temporary%'   -- Exclude temporary emails
```

### MATCHES Operator

Regular expression pattern matching:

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
order_date BETWEEN '2024-01-01' AND '2024-12-31'  -- This year
created_at BETWEEN TODAY() - INTERVAL 7 DAY AND TODAY()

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
email IS NOT NULL AND IS_EMAIL(email)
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

### NULLIF Function

Returns NULL if two values are equal:

```sql
-- Basic usage
NULLIF(status, 'unknown')       -- NULL if status is 'unknown'
NULLIF(age, 0)                  -- NULL if age is 0

-- Avoiding division by zero
total / NULLIF(count, 0)        -- NULL instead of error

-- Cleaning data
NULLIF(TRIM(comment), '')       -- NULL if empty string
NULLIF(LOWER(response), 'n/a')  -- NULL if N/A

-- In calculations
AVG(NULLIF(rating, 0))          -- Exclude zero ratings
```

### IF / IIF Functions

Conditional NULL handling:

```sql
-- IF function (if available)
IF(condition, true_value, false_value)
IF(age >= 18, 'Adult', 'Minor')

-- IFNULL / NVL (NULL handling)
IFNULL(email, 'No email')
NVL(phone, 'No phone')

-- Combining with other logic
IFNULL(
  CASE
    WHEN score >= 90 THEN 'A'
    WHEN score >= 80 THEN 'B'
    ELSE NULL
  END,
  'No grade'
)
```

## Type Conversion

### Explicit Conversion Functions

```sql
-- To Integer
TO_INT('42')                    -- String to integer
TO_INT(3.14)                   -- Float to integer (truncates)
TO_INT(true)                   -- Boolean to integer (1)

-- To Float
TO_FLOAT('3.14')               -- String to float
TO_FLOAT(42)                   -- Integer to float

-- To String
TO_STRING(42)                  -- Number to string
TO_STRING(true)                -- Boolean to string
TO_STRING(TODAY())             -- Date to string

-- To Date/DateTime
TO_DATE('2024-07-18')          -- String to date
TO_DATE('07/18/2024', 'MM/DD/YYYY')  -- With format
TO_DATETIME('2024-07-18 10:30:00')

-- To Boolean
TO_BOOLEAN('true')             -- String to boolean
TO_BOOLEAN(1)                  -- Number to boolean
TO_BOOLEAN('yes')              -- Various true values
```

### Safe Conversion with TRY_CAST

```sql
-- Returns NULL on conversion failure
TRY_CAST(age_string AS INTEGER)
TRY_CAST(date_string AS DATE)
TRY_CAST(price_string AS FLOAT)

-- Usage in conditions
CASE
  WHEN TRY_CAST(value AS INTEGER) IS NOT NULL THEN 'numeric'
  WHEN TRY_CAST(value AS DATE) IS NOT NULL THEN 'date'
  ELSE 'text'
END

-- Filtering valid conversions
TRY_CAST(postal_code AS INTEGER) IS NOT NULL  -- Numeric postal codes only
```

### Implicit Conversion

```sql
-- Automatic string to number
'10' + 5                        -- 15 (if supported)

-- Comparison with conversion
age > '18'                      -- String converted to number

-- Date string comparison
created_date > '2024-01-01'     -- String converted to date

-- Be explicit when possible
TO_INT(age_string) > 18         -- Clearer intent
```

## Advanced Examples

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
-- Bad: Implicit conversion
age > '18'

-- Good: Explicit types
age > 18

-- Better: With validation
IS_NUMERIC(age_string) AND TO_INT(age_string) > 18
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