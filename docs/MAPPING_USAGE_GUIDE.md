# Seaglass Mapping Feature Usage Guide

## Overview

A mapping document describes field-level data transformations declaratively: which source column becomes which target column, and which registered transformation produces it. Mapping documents are authored in **Nickel**. The `seaglass-mapping` crate parses and validates them (`MappingParser`) and applies them to a Polars `DataFrame` (`MappingExecutor`). The `Mapping` transformation's inline parameter takes a document as JSON; TOML is not a mapping format.

## Status

Mappings are a library feature today; no shipped binary runs them.

- `seaglass-cli` has no `mapping` subcommand (`seaglass-cli mapping validate ...` fails with `unrecognized subcommand 'mapping'`), and `--mapping FILE` is refused with exit code 3.
- The `Mapping` and `ValueMap` pipeline transformations are registered only by `seaglass_mapping::bridge::register_mapping_transformations()`, which no shipped binary calls. A pipeline that names either one fails `validate` and the run with `Unknown transformation type 'Mapping'; the Mapping and ValueMap transformations exist but are registered only by an embedding binary that calls seaglass_mapping::bridge::register_mapping_transformations()` (exit code 3), so the name is not a spelling mistake to fix.
- A `Mapping` transformation without a `field` parameter evaluates to a `__MAPPING__:` marker string instead of mapped columns, even when it is registered. `MappingExecutor` is what applies a whole document; the `seaglass-mapping` tests run `examples/mappings/customer_mapping.ncl` and `customer_mapping_v2.ncl` through it.

From the CLI, write the same steps as pipeline transformations. Every transformation a mapping helper emits, except `ValueMap`, is also a registered pipeline transformation (`RenameColumn`, `Split`, `LowerCase`, `RegexReplace`, `ParseDate`, `Concatenate`, and so on; see [transformations.md](transformations.md)).

## Mapping Document Structure

### Basic Structure

A document has `metadata`, `source`, `target`, `mappings`, and optionally `validation`. `examples/mappings/customer_mapping.ncl` is the complete reference example; its mappings begin like this:

```nickel
let M = import "mappings.ncl" in

{
  metadata = {
    description = "Maps customer data from CRM export to warehouse format",
    name = "Customer Data Mapping",
    version = "1.0"
  },
  source = { format = "csv" },
  target = { format = "parquet" },
  mappings = [
    M.rename "CustomerID" "customer_id",
    M.split "FullName" "first_name" " " 0,
    M.lower "EmailAddress" "email"
  ]
}
```

Mapping endpoints accept `csv`, `json`, `parquet`, and `xml`.

### Available Helpers

Each `M.*` helper (from `mappings.ncl`) builds one field mapping: a `source_field`, a `target_field`, and a `transformation_type` with its `params`. The `transformation_type` is the name of a registered transformation, such as `LowerCase`, not a snake_case alias; the names are checked against the transformation catalog when the document is parsed.

1. **String operations**
   - `M.rename src tgt`, `M.lower`, `M.upper`, `M.trim`, `M.length`, `M.capitalize`, `M.normalize_ws`, `M.remove_non_alnum` (each `src tgt`)
   - `M.substring src tgt start length`
   - `M.split src tgt delimiter index`
   - `M.regex_replace src tgt pattern replacement`
   - `M.value_map src tgt { Active = "true", ... } default`

2. **Numeric operations**
   - `M.round src tgt places`, `M.ceil`, `M.floor`, `M.abs`

3. **Date/time operations**
   - `M.parse_date src tgt format`, `M.format_date src tgt format`, `M.add_days src tgt days`
   - `M.extract_year`, `M.extract_month`, `M.extract_day` (each `src tgt`)

4. **Column and type operations**
   - `M.fill_null src tgt value`
   - `M.to_string`, `M.to_int`, `M.to_float` (each `src tgt`)

5. **Multiple sources**
   - `M.concat [sources] tgt separator`

6. **Any other registered transformation**
   - `M.mapping src tgt "TransformationName"`, or `M.mapping_with src tgt "TransformationName" { param = "value" }` when it takes parameters

### Transform Examples

These entries are lines of `examples/mappings/customer_mapping.ncl`.

#### Split Transform
```nickel
M.split "FullName" "first_name" " " 0,
M.split "FullName" "last_name" " " 1,
```

#### Value Mapping
```nickel
M.value_map "Status" "is_active" {
  Active = "true",
  Inactive = "false",
  Pending = "true",
} "false",
```

#### Date Parsing
```nickel
M.parse_date "RegistrationDate" "created_at" "%m/%d/%Y",
```

#### Multiple Source Fields
```nickel
M.concat ["AddressLine1", "City", "State", "ZipCode"] "full_address" ", ",
```

`M.concat` requires at least two source columns and preserves each exact column
name, including commas. It joins non-null values in source order with the
separator, omits null values without extra separators, and yields an empty
string if every source is null. The result is written to `full_address`.
Pipeline `T.concatenate` remains the separate binary-column transformation.

`M.fill_null "nickname" "nickname_clean" "unknown"` writes the registered
`FillNull` string parameter `value`, replacing only null source values; it
preserves non-null strings, including empty strings. Unlike `M.value_map`,
which may use a `default` parameter, `M.fill_null` requires a string `value`.

The Rust `mapping_to_nickel_with_stdlib` and
`pipeline_to_nickel_with_stdlib` exporters preserve literal `%{...}` text,
quoted field names, and null-valued JSON fields. Mapping helper calls are used
only when parameter types round-trip: `FillNull.value` is a string, while
`Round.decimals` and `Split.index` are numbers. Nonmatching records remain raw
Nickel records rather than silently changing their parameter types.

Strict mapping evaluation preserves full-width JSON integers in `params` and
validation `default_value`, including `2^53 + 1`, `i64::MIN`, and `u64::MAX`.
The Nickel value is exported to exact JSON before Rust deserialization.
Numbers outside JSON's integer range (such as `1e100`) retain normal `f64`
precision. Individual runtime transformations can still impose narrower
parameter bounds.

### Validation Rules

```nickel
validation = {
  on_error = "skip",  # skip, fail, or default
  validation_rules = [
    V.mapping_not_null "customer_id" "Customer ID is required",
    V.mapping_regex "email" "^[\\w.-]+@[\\w.-]+\\.\\w+$" "Invalid email format"
  ]
}
```

For Nickel-authored `MappingDocument` validation, import `validations.ncl`
as `V`. `V.mapping_range "amount" 0 10 "Amount out of range"` emits numeric
`min` and `max` fields (inclusive), not a pattern string.
`V.mapping_length "name" 2 4 "Invalid length"` emits inclusive UTF-8
character-count bounds.
Both helpers reject reversed bounds; length bounds must be unsigned 32-bit
integers. Use a rule record with only `min` or only `max` (or `min_length`
or `max_length`) for one-sided ranges. The mapping helpers
`V.mapping_not_null`, `V.mapping_regex`, `V.mapping_range`, and
`V.mapping_length` cover the four supported mapping rules; pipeline-only
`V.unique` and `V.rule` are not mapping validation rules.
A `regex` rule must include `pattern`; the empty regex `""` is valid and
matches every non-null string. With `on_error = "default"`, every rule must
include a scalar `default_value` (an empty rule list remains valid).
Mapping `on_error` accepts `skip`, `fail`, or `default`: `skip` filters invalid
rows, `fail` rejects the entire mapping when any row fails a rule (including
null results), and `default` replaces invalid values with each rule's scalar
`default_value`. Failure is checked when lazy mappings are materialized.

Authored mapping imports use `MappingStrict`: metadata, source, target, and
`FieldMapping` records are required, and unknown endpoint/field options are
rejected rather than discarded during deserialization. The expression-mapping
cookbooks in `examples/mappings/customer_status.ncl`,
`data_quality_mappings.ncl`, `geographic_mappings.ncl`, and
`multi_column_mappings.ncl` are inventory-only Nickel expressions, **not**
`MappingDocument` inputs. Do not pass them to the mapping parser.

## The `Mapping` Transformation

When a host registers it (see Status), the `Mapping` pipeline transformation takes these parameters:

| Parameter | Meaning |
| --- | --- |
| `mapping_source` | `file` (default) or `inline` |
| `mapping_path` | Path to a Nickel or JSON mapping document, when `mapping_source` is `file` |
| `mapping_content` | The mapping document as JSON, when `mapping_source` is `inline` |
| `field` | Map only this source field; omitted, the whole document is the mapping |

`ValueMap` takes `mappings` (a JSON object of source value to target value) and an optional `default`.

## Best Practices

1. **Version Your Mappings**: Include version numbers in metadata for tracking changes
2. **Document Transforms**: Use descriptions to explain complex mappings
3. **Validate Early**: Test mappings with sample data before production use
4. **Use Templates**: Generate templates from schemas to ensure field coverage
5. **Handle Errors**: Configure appropriate error handling (skip/fail/default)
6. **Test Edge Cases**: Include validation rules for data quality

## Troubleshooting

### Common Issues

1. **"Transform not found"**: A `transformation_type` must be a registered transformation name (`LowerCase`, `RegexReplace`, ...); `seaglass-cli list-transformations` lists them
2. **"Missing parameter"**: Ensure required params are provided for transforms
3. **"Type mismatch"**: Verify source data types match transform expectations
4. **"Field not found"**: Check source field names match your data

### Debug Tips

- Parse the document with `MappingParser::parse_file` to see contract and catalog errors before executing it
- Run `MappingExecutor` on a few rows first to check the output columns
- Check logs for transformation details

## Performance Considerations

- Mappings use Polars' lazy evaluation for efficiency
- Complex transforms may impact performance on large datasets
- Consider using native format conversions when possible
- Cache parsed mapping documents for repeated use
