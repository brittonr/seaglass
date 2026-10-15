# Memoization Improvements for Dioxus Components

This document outlines the memoization opportunities implemented to improve performance in Seaglass Dioxus components.

## Overview

Memoization using `use_memo` helps avoid expensive re-computations on every render by caching results until dependencies change. This is particularly important for:
- Data transformations and filtering
- Complex string parsing operations
- Collection processing
- UI calculations based on data

## Implemented Memoizations

### 1. DataTable Component - Table Data Extraction
**File**: `src/components/dtables.rs`
**Computation**: Extracting and formatting table data from DataFrame
**Performance Impact**: HIGH - Avoids re-processing potentially thousands of rows on every render

```rust
// Before: Called on every render
let table_data = DataFrameDisplayService::extract_table_data_cached(&df, 0, 100, 50);

// After: Only recalculates when DataFrame changes
let table_data = use_memo(move || {
    DataFrameDisplayService::extract_table_data_cached(&df, 0, 100, 50)
});
```

### 2. TransformationList - Available Columns Computation
**File**: `src/components/transformationlist/main.rs`
**Computation**: Determining available columns from multiple data sources
**Performance Impact**: MEDIUM - Avoids multiple DataFrame inspections

```rust
// Memoized to only recalculate when node data changes
let available_columns = use_memo(move || {
    // Complex logic checking input_df, output_df, and original_df
});
```

### 3. TransformationParamsRenderer - Parameter Parsing
**File**: `src/components/transformation_params_renderer.rs`
**Computation**: Parsing parameter strings into HashMaps
**Performance Impact**: MEDIUM - Avoids repeated string parsing

```rust
// Memoized parameter parsing
let params_map = use_memo(move || {
    parse_params_string(&transformation_type, &props.params_string, &props.separator_string)
});
```

### 4. NodeComp - Available Input Sources
**File**: `src/components/nodecomp.rs`
**Computation**: Building list of available input sources
**Performance Impact**: LOW-MEDIUM - Avoids pipeline traversal

```rust
// Memoized available sources list
let available_sources = use_memo(move || {
    NodeService::get_available_input_sources(node_n, &pipeline_state)
});
```

### 5. TypeConversionMenu - Valid Type Conversions
**File**: `src/components/dtables.rs`
**Computation**: Determining valid type conversions based on column type
**Performance Impact**: LOW - Small computation but called frequently

```rust
// Memoized type conversion options
let conversions = use_memo(move || {
    ColumnTypeService::get_valid_conversions(&current_type)
});
```

### 6. Initial Output Mode Calculation
**File**: `src/components/transformationlist/main.rs`
**Computation**: Determining default output mode for transformations
**Performance Impact**: LOW - Small computation

```rust
let initial_output_mode = use_memo(move || {
    if matches!(available_transformations[0].as_str(), "Filter" | "Sort" | ...) {
        "replace".to_string()
    } else {
        "newcolumn".to_string()
    }
});
```

## Additional Memoization Opportunities

### Not Yet Implemented (Future Work)

1. **Pipeline Validation Results**
   - Cache validation results until pipeline structure changes
   - Would avoid re-validating entire pipeline on every render

2. **Node Dependency Calculations**
   - Cache DAG traversal results for execution order
   - Only recalculate when connections change

3. **Search/Filter Results**
   - Memoize filtered transformation lists
   - Memoize search results in data tables

4. **Render Node Calculations** 
   - Cache node position calculations in flow view
   - Cache connection line coordinates

## Best Practices for Adding Memoization

1. **Identify Expensive Operations**:
   - Look for operations with O(n) or worse complexity
   - Operations that process entire collections
   - Complex string manipulations
   - Multiple conditional checks

2. **Choose Correct Dependencies**:
   - Include all values that affect the computation
   - Use minimal dependencies to avoid unnecessary recalculations
   - Consider using specific fields instead of entire objects

3. **Measure Impact**:
   - Profile before and after adding memoization
   - Ensure the memoization overhead doesn't exceed the savings
   - Monitor memory usage for large cached values

4. **Common Patterns**:
   ```rust
   // Simple value memoization
   let computed = use_memo(move || expensive_computation(input));
   
   // With multiple dependencies
   let result = use_memo(move || {
       complex_operation(dep1, dep2, dep3)
   });
   
   // Conditional memoization
   let value = use_memo(move || {
       if should_compute {
           Some(expensive_operation())
       } else {
           None
       }
   });
   ```

## Performance Monitoring

To verify the impact of these memoizations:

1. Use browser DevTools Performance tab
2. Look for reduced render times in components
3. Monitor memory usage to ensure reasonable cache sizes
4. Use React DevTools Profiler (works with Dioxus in some cases)

## Conclusion

These memoization improvements should significantly reduce unnecessary computations, especially when:
- Working with large datasets
- Frequently switching between nodes
- Hovering over UI elements
- Typing in input fields

The most impactful improvements are in the DataTable and TransformationList components, which process the most data.