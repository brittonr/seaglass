# Regular Expressions in Seaglass

## Overview

Seaglass provides regex support across transformations and validations. The `RegexValidate`, `RegexExtract`, and `RegexReplace` transformations also accept predefined pattern shortcuts for common formats.

## Predefined Patterns

Use these shortcuts by writing the name with a leading colon (`:`) as the
`pattern` of `RegexValidate`, `RegexExtract`, or `RegexReplace`. Names are
case-insensitive, and a `:name` that is not listed is used as a regular
expression as written. Each shortcut matches the **whole value** (it is
anchored with `^` and `$`), so `:phone` recognizes a cell that is a phone
number, not a number inside longer text; write an unanchored regex to find one
in text. `MATCHES` conditions in filters and validations do not expand
shortcuts; write the regular expression there (see below).

### Contact Information
- `:email` - Email addresses (e.g., user@example.com)
- `:phone` - US phone numbers (e.g., (555) 123-4567, 555-123-4567)
- `:intl_phone` - International phone numbers (e.g., +1234567890)
- `:url` - Web URLs (e.g., https://example.com)

### Location & Identification
- `:zip` - US ZIP codes (e.g., 12345, 12345-6789)
- `:ssn` - Social Security Numbers (e.g., 123-45-6789)
- `:ipv4` - IPv4 addresses (e.g., 192.168.1.1)

### Data Formats
- `:date` - ISO dates (e.g., 2023-12-25)
- `:time` - 24-hour time (e.g., 14:30, 14:30:45)
- `:credit_card` - Credit card numbers (13-19 digits)
- `:hex_color` - Hex color codes (e.g., #FF5733)
- `:identifier` - Programming identifiers (e.g., variable_name, _privateVar)

## Using Predefined Patterns

### In Transformations

#### RegexValidate
```nickel
{ "type" = "RegexValidate", column = "email", params = { pattern = ":email" } },
```

#### RegexExtract
Returns the selected capture group (`group`, default `0` = the whole match) of the
first match, or null when the pattern does not match. A shortcut such as `:zip`
is anchored, so group 0 is the whole cell; a custom unanchored pattern such as
`\d+` returns only the matched part of the cell.
```nickel
{ "type" = "RegexExtract", column = "zip", params = { pattern = ":zip" } },
```

#### RegexReplace
```nickel
{
  "type" = "RegexReplace",
  column = "phone",
  params = { pattern = ":phone", replacement = "XXX-XXX-XXXX" },
},
# A cell that is a phone number becomes XXX-XXX-XXXX; other text is unchanged
```

### In Validations

This record is an entry of a node's `validations` list.
`MATCHES` takes a regular expression, not a shortcut, and matches the whole
value. A validation reports its findings and never removes rows, whatever its
`mode`; use a `Filter` transformation to drop rows. `[.]` matches a literal dot without escaping. The column must be text:
`MATCHES` on a numeric column fails, so convert it with `ToString` first.
```nickel
{
  name = "validate_email",
  expression = "email MATCHES '^[^@]+@[^@]+[.][a-z]{2,}$'",
  mode = "warn",
  error_message = "Invalid email format",
},
```

## Custom Patterns

You can also use custom regex patterns:

### Basic Examples
```text
# Match product codes like ABC-1234
pattern = "^[A-Z]{3}-\\d{4}$"

# Match version numbers like 1.2.3
pattern = "^\\d+\\.\\d+\\.\\d+$"

# Match usernames (alphanumeric + underscore, 3-20 chars)
pattern = "^[a-zA-Z0-9_]{3,20}$"
```

### Advanced Examples
```nickel
# Extract area code from phone number
{
  "type" = "RegexExtract",
  column = "phone",
  params = { pattern = "\\((\\d{3})\\)", group = "1" },
},

# Replace sensitive data with mask
{
  "type" = "RegexReplace",
  column = "ssn",
  params = { pattern = "\\d{3}-\\d{2}-(\\d{4})", replacement = "XXX-XX-$1" },
},
```

## Regex Transformations

All three regex transformations refuse an empty `pattern` with `Invalid parameter
value '' for pattern: must not be empty`: an empty pattern matches between every
pair of characters, so `RegexReplace` would insert its replacement throughout the
text (`ab` became `XaXbX`) and `RegexValidate` would pass every value.

### RegexValidate
Returns a boolean column indicating whether values match the pattern.

**Use cases:**
- Data quality checks
- Creating filter conditions
- Validation reporting

**Example:**
```nickel
{
  "type" = "RegexValidate",
  column = "email",
  params = { pattern = ":email" },
  output_mode = "newcolumn",
},
# Creates: email_RegexValidate (true/false); without output_mode the email column
# itself is replaced by the result
```

### RegexExtract
Extracts text matching a pattern or a specific capture group.

**Use cases:**
- Parsing structured data
- Extracting components (area codes, domains, etc.)
- Data normalization

**Example:**
```nickel
{
  "type" = "RegexExtract",
  column = "email",
  params = { pattern = "@([^.]+)\\.", group = "1" },
},
# Extracts domain name from email
```

`group` defaults to `0`, the whole match. A `group` the pattern does not define,
such as `group = "2"` on the pattern above, fails the run with `Invalid parameter
value '2' for group: the pattern has 1 capture group, so group must be 0 (the
whole match) or 1`, as does a `group` that is not a non-negative integer. A row the
pattern does not match gets an empty cell.

### RegexReplace
Replaces text matching a pattern with a replacement string.

**Use cases:**
- Data masking/anonymization
- Format standardization
- Data cleaning

**Example:**
```nickel
{
  "type" = "RegexReplace",
  column = "phone",
  params = { pattern = "[^0-9]", replacement = "" },
},
# Removes all non-numeric characters
```

## Pattern Syntax Guide

### Common Regex Elements
- `.` - Any character
- `*` - Zero or more
- `+` - One or more
- `?` - Zero or one
- `^` - Start of string
- `$` - End of string
- `[]` - Character class
- `()` - Capture group
- `|` - Alternation (OR)

### Character Classes
- `\d` - Digit (0-9)
- `\D` - Non-digit
- `\w` - Word character (a-z, A-Z, 0-9, _)
- `\W` - Non-word character
- `\s` - Whitespace
- `\S` - Non-whitespace

### Quantifiers
- `{n}` - Exactly n times
- `{n,}` - n or more times
- `{n,m}` - Between n and m times

## Best Practices

1. **Use predefined patterns** in the regex transformations when a whole-value check is what you need
2. **Test patterns** thoroughly before deploying to production
3. **Use non-capturing groups** `(?:...)` when you don't need the match
4. **Escape special characters** with backslash when matching literally
5. **Consider performance** - complex patterns can be slow on large datasets
6. **Document custom patterns** for future reference

## Examples by Use Case

### Data Validation
```nickel
{
  name = "contact_validation",
  expression = "email MATCHES '^[^@]+@[^@]+[.][a-z]{2,}$' AND phone MATCHES '^[0-9]{3}-[0-9]{3}-[0-9]{4}$'",
  mode = "warn",
  error_message = "Invalid contact details",
},
```

### Data Extraction
```nickel
# Extract structured data from text
{
  "type" = "RegexExtract",
  column = "log_entry",
  params = { pattern = "ERROR: (.*?) at line (\\d+)", group = "1" },
},
```

### Data Cleaning
```nickel
# Standardize phone number format
{
  "type" = "RegexReplace",
  column = "phone",
  params = { pattern = "[-.\\s()]", replacement = "" },
},
```

### Data Masking
```nickel
# Mask credit card numbers
{
  "type" = "RegexReplace",
  column = "credit_card",
  params = { pattern = "(\\d{4})(\\d{8})(\\d{4})", replacement = "$1********$3" },
},
```