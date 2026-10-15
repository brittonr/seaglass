# Mapping Feature - Seaglass Integration

## Overview

The mapping feature has been refactored to fully leverage Seaglass's existing transformation system rather than creating a parallel implementation. This ensures consistency, reduces code duplication, and automatically supports all current and future Seaglass transformations.

## Key Changes

### 1. Using Seaglass Transformation Names

Instead of defining its own transform types, the mapping feature now uses Seaglass's exact transformation names:

**Before (Parallel System):**
```toml
transform = "upper"
params = { from_format = "%Y-%m-%d", to_format = "%d/%m/%Y" }
```

**After (Seaglass Integration):**
```toml
transformation_type = "UpperCase"  # Seaglass's exact name
params = { format = "%Y-%m-%d" }   # Seaglass's parameter names
```

### 2. Automatic Name Mapping

For backward compatibility and user convenience, simplified names are automatically mapped to Seaglass names:

```toml
# User writes:
transformation_type = "upper"

# Automatically mapped to:
transformation_type = "UpperCase"
```

### 3. Registry-Based Validation

The parser now validates transformations against the registry:

```rust
// Check if transformation exists
if get_transformation(seaglass_type).is_none() {
    return Err(InvalidTransform);
}

// Use metadata for parameter validation
let metadata = get_transformation_metadata(seaglass_type);
validate_params_with_metadata(params, metadata)?;
```

### 4. Direct Transformation Execution

Instead of reimplementing transform logic, mappings now use the registry directly:

```rust
// Get transformation from registry
let transform = get_transformation("UpperCase")?;

// Execute using registry
transform.execute(&args)
```

## Transformation Name Mappings

| Simplified Name | Seaglass Name | Category |
|----------------|---------------|----------|
| `upper` | `UpperCase` | String |
| `lower` | `LowerCase` | String |
| `trim` | `Trim` | String |
| `split` | `Split` | String |
| `concat` | `Concatenate` | String |
| `replace` | `Replace` | String |
| `round` | `Round` | Numeric |
| `add` | `Add` | Numeric |
| `value_map` | `ValueMap` | Data |
| `filter` | `Filter` | Data |
| `regex_replace` | `RegexReplace` | Regex |
| `parse_date` | `ParseDate` | DateTime |
| `to_int` | `ToInt` | Type |

## Parameter Name Mappings

Some parameters are automatically mapped for compatibility:

| Mapping Param | Seaglass Param | Used By |
|--------------|----------------|---------|
| `from` | `from` | Replace |
| `to` | `to` | Replace |
| `delimiter` | `delimiter` | Split |
| `separator` | `separator` | Concatenate |
| `decimals` | `decimals` | Round |
| `format` | `format` | ParseDate |

## Benefits of Integration

### 1. **No Code Duplication**
- Single implementation of each transformation
- Shared validation logic
- Consistent behavior

### 2. **Automatic Feature Support**
- New transformations immediately available in mappings
- Parameter changes automatically reflected
- UI can generate forms from metadata

### 3. **Better Testing**
- Reuse existing transformation tests
- Single test suite for all transformations
- Consistent test coverage

### 4. **Performance**
- Leverages optimized Polars expressions
- Benefits from transformation improvements
- Consistent memory usage patterns

## Migration Guide

### For Existing Mapping Files

1. Change `transform` to `transformation_type`:
   ```toml
   # Old
   transform = "upper"
   
   # New (both work)
   transformation_type = "upper"  # Auto-mapped
   transformation_type = "UpperCase"  # Direct
   ```

2. Update parameter names if needed:
   ```toml
   # Old
   params = { from_format = "%Y-%m-%d" }
   
   # New
   params = { format = "%Y-%m-%d" }
   ```

3. Add output mode if needed:
   ```toml
   output_mode = "NewColumn"  # Creates new column
   output_mode = "Replace"    # Replaces existing
   ```

### For Code Using Mappings

The API remains the same:
```rust
let doc = MappingParser::parse_file("mapping.toml")?;
let executor = MappingExecutor::new(doc);
let result = executor.execute(df)?;
```

## Example: Complete Integration

```toml
# Modern mapping using Seaglass syntax
[[mappings]]
source_field = "name"
target_field = "name_upper"
transformation_type = "UpperCase"  # Direct Seaglass name
output_mode = "NewColumn"          # Explicit output mode

# Backward compatible (auto-mapped)
[[mappings]]
source_field = "email"
target_field = "email_lower"
transformation_type = "lower"      # Mapped to "LowerCase"

# Using registry-validated parameters
[[mappings]]
source_field = "price"
target_field = "price_rounded"
transformation_type = "Round"
params = { decimals = "2" }        # Validated against registry

# Complex transformation
[[mappings]]
source_field = "status"
target_field = "is_active"
transformation_type = "ValueMap"
params = {
    mappings = '{"active": "true", "inactive": "false"}',
    default = "false"
}
where_clause = "status IS NOT NULL"  # Seaglass conditional execution
```

## Future Enhancements

1. **Dynamic UI Generation**: Use transformation metadata to generate mapping UI
2. **Validation Preview**: Show which transformations will be applied
3. **Performance Hints**: Use registry performance hints for optimization
4. **Custom Transformations**: Register custom transforms that work in mappings