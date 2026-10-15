# Regular Expressions in Seaglass

## Overview

Seaglass provides powerful regex support across transformations and validations, with a unified system that includes predefined patterns for common use cases.

## Predefined Patterns

Use these patterns by prefixing with a colon (`:`) in any regex field:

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
```toml
[[pipeline.nodes.transformations]]
type = "RegexValidate"
column = "email"
params = { pattern = ":email" }
```

#### RegexExtract
```toml
[[pipeline.nodes.transformations]]
type = "RegexExtract"
column = "contact_info"
params = { pattern = ":phone", group = "0" }
```

#### RegexReplace
```toml
[[pipeline.nodes.transformations]]
type = "RegexReplace"
column = "phone"
params = { pattern = ":phone", replacement = "XXX-XXX-XXXX" }
```

### In Validations
```toml
[[pipeline.nodes.validations]]
name = "validate_email"
condition = "email MATCHES ':email'"
mode = "Warn"
message = "Invalid email format"
```

## Custom Patterns

You can also use custom regex patterns:

### Basic Examples
```toml
# Match product codes like ABC-1234
pattern = "^[A-Z]{3}-\\d{4}$"

# Match version numbers like 1.2.3
pattern = "^\\d+\\.\\d+\\.\\d+$"

# Match usernames (alphanumeric + underscore, 3-20 chars)
pattern = "^[a-zA-Z0-9_]{3,20}$"
```

### Advanced Examples
```toml
# Extract area code from phone number
[[pipeline.nodes.transformations]]
type = "RegexExtract"
column = "phone"
params = { pattern = "\\((\\d{3})\\)", group = "1" }

# Replace sensitive data with mask
[[pipeline.nodes.transformations]]
type = "RegexReplace"
column = "ssn"
params = { pattern = "\\d{3}-\\d{2}-(\\d{4})", replacement = "XXX-XX-$1" }
```

## Regex Transformations

### RegexValidate
Returns a boolean column indicating whether values match the pattern.

**Use cases:**
- Data quality checks
- Creating filter conditions
- Validation reporting

**Example:**
```toml
[[pipeline.nodes.transformations]]
type = "RegexValidate"
column = "email"
params = { pattern = ":email" }
# Creates new column: email_valid (true/false)
```

### RegexExtract
Extracts text matching a pattern or a specific capture group.

**Use cases:**
- Parsing structured data
- Extracting components (area codes, domains, etc.)
- Data normalization

**Example:**
```toml
[[pipeline.nodes.transformations]]
type = "RegexExtract"
column = "email"
params = { pattern = "@([^.]+)\\.", group = "1" }
# Extracts domain name from email
```

### RegexReplace
Replaces text matching a pattern with a replacement string.

**Use cases:**
- Data masking/anonymization
- Format standardization
- Data cleaning

**Example:**
```toml
[[pipeline.nodes.transformations]]
type = "RegexReplace"
column = "phone"
params = { pattern = "[^0-9]", replacement = "" }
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

1. **Use predefined patterns** when possible for better maintainability
2. **Test patterns** thoroughly before deploying to production
3. **Use non-capturing groups** `(?:...)` when you don't need the match
4. **Escape special characters** with backslash when matching literally
5. **Consider performance** - complex patterns can be slow on large datasets
6. **Document custom patterns** for future reference

## Examples by Use Case

### Data Validation
```toml
# Validate multiple formats in one node
[[pipeline.nodes.validations]]
name = "contact_validation"
condition = "email MATCHES ':email' AND phone MATCHES ':phone'"
mode = "Filter"
```

### Data Extraction
```toml
# Extract structured data from text
[[pipeline.nodes.transformations]]
type = "RegexExtract"
column = "log_entry"
params = { pattern = "ERROR: (.*?) at line (\\d+)", group = "1" }
```

### Data Cleaning
```toml
# Standardize phone number format
[[pipeline.nodes.transformations]]
type = "RegexReplace"
column = "phone"
params = { pattern = "[-.\\s()]", replacement = "" }
```

### Data Masking
```toml
# Mask credit card numbers
[[pipeline.nodes.transformations]]
type = "RegexReplace"
column = "credit_card"
params = { pattern = "(\\d{4})(\\d{8})(\\d{4})", replacement = "$1********$3" }
```