# Cross-Column Validation Guide

Cross-column validation checks relationships between the columns of a row, such as an end date after a start date. It needs no special syntax: a validation rule's `expression` is a SQL-like predicate that every row must satisfy, and an identifier that is not quoted as a string literal names a column, so the predicate can compare two columns.

## Overview

Rules live in a node's `validations` list. `V.rule name expression message details` from the `validations.ncl` helper builds one; `details` must give `mode` and `description` and may add `severity`, `column`, `tags`, and the other optional fields. A row for which the expression is false or NULL is a violation.

A rule record also accepts a `where_clause` field that limits the rows the rule checks: the `expression` is evaluated only on rows where the clause is true (see the Conditional Rules section of the [validations guide](validations.md)). A rule with only a `where_clause` fails the run with `Validation 'name' is enabled but missing an expression`.

## Syntax

```nickel
let V = import "validations.ncl" in
{
  version = "0.1.0",
  io = {
    input_files = ["data/orders.csv"],
    output_file = "output/checked_orders.csv",
  },
  pipeline = [
    {
      id = "date_validation",
      name = "Validate Date Ranges",
      input_source = "original",
      transformations = [],
      validations = [
        V.rule "end_after_start" "end_date > start_date"
          "End date must be after the start date" {
          mode = "fail", # or "warn"
          description = "End dates follow start dates",
        },
      ],
    },
  ],
}
```

Dates in a CSV are text, and two text values compare as text, which orders ISO `YYYY-MM-DD` dates correctly.

## Examples

Each example is one entry of a node's `validations` list.

### 1. Date Range Validation

Ensure end dates are after start dates:

```nickel
V.rule "end_after_start" "end_date > start_date"
  "End date must be after the start date" {
  mode = "fail",
  description = "End dates follow start dates",
}
```

### 2. Min/Max Range Validation

Ensure minimum values are less than or equal to maximum values:

```nickel
V.rule "min_not_above_max" "min_value <= max_value"
  "Minimum must not exceed maximum" {
  mode = "warn",
  description = "Minimum values stay at or below maximum values",
}
```

### 3. Password Confirmation

Validate that password and confirmation fields match:

```nickel
V.rule "passwords_match" "password == confirm_password"
  "Password and confirmation differ" {
  mode = "fail",
  description = "Password and confirmation must be identical",
}
```

### 4. Price Calculation Validation

Validate that calculated totals match expected values (with tolerance for floating point):

```nickel
V.rule "total_matches_price"
  "total >= (price * quantity - 0.01) AND total <= (price * quantity + 0.01)"
  "Total does not match price times quantity" {
  mode = "warn",
  description = "Totals agree with price times quantity within a cent",
}
```

### 5. Complex Multi-Column Conditions

Combine multiple cross-column checks:

```nickel
V.rule "value_within_range"
  "min_value <= current_value AND current_value <= max_value AND min_value < max_value"
  "Value is outside its range" {
  mode = "warn",
  description = "The current value lies within a non-empty range",
}
```

### 6. Conditional Cross-Column Validation

Only validate relationships when certain conditions are met. An `OR` whose first side holds accepts the row, so the second comparison applies only to rows where `price` is positive:

```nickel
V.rule "discount_below_price" "(price <= 0) OR (discount_price < price)"
  "Discount price must be below the price" {
  mode = "warn",
  description = "Only rows with a positive price are compared",
}
```

## Column vs Literal Values

The parser distinguishes between column references and literal values:

- **Column reference**: `status == active` (compares status column with active column)
- **String literal**: `status == 'active'` (compares status column with the string "active")
- **Numeric literal**: `age > 18` (compares age column with the number 18)

Column-removal and rename checks also inspect transformation WHERE clauses,
validation expressions, and expression parameters. Operators do not need spaces:
`amount>=10 AND status='ok'` depends on `amount` and `status`, not on the
literal `ok`. Qualified identifiers retain their full dotted name: `t.amount`
depends on `t.amount`, not `amount`. SQL line and block comments do not
contribute dependencies. Dependency checks recognize regex matching (`~`, `!~`),
PostgreSQL-style casts such as `amount::DOUBLE`, string concatenation (`||`),
and leading-dot decimals such as `.5`. SQL keyword-shaped column names are
contextual: `escape > 0` references the `escape` column, while `ESCAPE` after
`LIKE 'A%'` is syntax. A single-quoted SQL literal may end with a backslash
before its closing quote because backslash does not escape a quote in the SQL
dialect used here. Dependency checks use a conservative lexical scan, not the
execution SQL parser: unsupported tokens, malformed casts or regex operators,
unterminated quotes, and unterminated block comments block removal and rename.

Malformed or unsupported JSON column-list parameters (`by`, `subset`, `columns`)
also block column removal and rename, because they may reference any column.

For a `Filter` with a nonblank top-level `where_clause`, that clause is the
effective predicate: shadowed `params.condition` and `params.where_clause`
do not keep unrelated columns from being removed or renamed. Without it,
dependency checks conservatively inspect parameter predicates.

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

There is no date arithmetic: `ship_date <= order_date + 2` cannot be evaluated, even after casting both columns to dates.

## Error Reporting

What a violation does depends on the rule's `mode`:

- `warn`: reported as a warning; the run continues and publishes its output.
- `collect`: reported as an error; the run continues and publishes its output.
- `fail` (or `strict`): the run stops after the rule is evaluated, publishes nothing, and exits with code 4. The error names the first violating rows, for example `first violations: column 'active', row 1, value 'x'; ...`.
- `skip`: the rule is not evaluated.

Rows are counted from 0. A rule that cannot be evaluated is reported in its own mode as a "Validation execution error" finding, so in `warn` mode the run still succeeds.

## Performance Considerations

- Cross-column validations are evaluated using Polars' efficient columnar operations
- Complex expressions with multiple columns may impact performance on very large datasets
- Consider using `warn` mode during development to identify all violations at once

## Complete Example

Here's a complete pipeline demonstrating various cross-column validations. A node's validations run against the node's input, so each rule checks the data that flows into its own node:

```nickel
let V = import "validations.ncl" in
{
  version = "0.1.0",
  io = {
    input_files = ["data/orders.csv"],
    output_file = "output/validated_orders.csv",
  },
  pipeline = [
    # First, validate date relationships
    {
      id = "date_check",
      name = "Date Validation",
      input_source = "original",
      transformations = [],
      validations = [
        V.rule "dates_in_order"
          "order_date <= ship_date AND ship_date <= delivery_date"
          "Dates must not go backwards" {
          mode = "warn",
          description = "Order, ship, and delivery dates must be in order",
        },
      ],
    },
    # Then validate pricing
    {
      id = "price_check",
      name = "Price Validation",
      input_source = "date_check",
      transformations = [],
      validations = [
        V.rule "totals_add_up"
          "subtotal == (unit_price * quantity) AND total == (subtotal + tax + shipping)"
          "Subtotal and total must add up" {
          mode = "warn",
          description = "Totals are recomputed from their parts",
        },
      ],
    },
    # Finally, validate business rules
    {
      id = "business_rules",
      name = "Business Rule Validation",
      input_source = "price_check",
      transformations = [],
      validations = [
        V.rule "express_is_tracked"
          "(shipping_type != 'express') OR (tracking_id IS NOT NULL)"
          "Express shipments need a tracking id" {
          mode = "fail",
          description = "Express shipments must carry a tracking id",
        },
      ],
    },
  ],
}
```

This pipeline ensures data integrity across multiple related columns, catching inconsistencies early in the data processing pipeline.
