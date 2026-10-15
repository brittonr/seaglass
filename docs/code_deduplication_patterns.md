# Code Deduplication Patterns and Utilities

This document describes the advanced code deduplication patterns identified and refactored in the Seaglass codebase, along with examples of how to use the new utilities.

## Overview

During the comprehensive analysis, several recurring patterns were identified across 40+ service modules:

1. **Error handling patterns**: Similar error creation and conversion code
2. **Validation patterns**: Repeated validation logic for common scenarios
3. **File I/O patterns**: Similar file reading/writing with error handling
4. **DataFrame conversions**: Repeated DataFrame to various format conversions
5. **UI event handling**: Common event handler patterns in components
6. **Configuration loading**: Repeated config parsing and validation

## New Utility Modules

### 1. Error Conversions (`src/utils/error_conversions.rs`)

Provides standardized error conversion functions and traits:

```rust
use crate::utils::error_conversions::{CommonResult, PolarsErrorExt, IoErrorExt, Validator};

// Convert Polars errors with context
let df = some_operation()
    .map_err(|e| e.to_data_error("processing customer data"))?;

// Convert I/O errors with file context
let content = std::fs::read_to_string(&path)
    .map_err(|e| e.to_file_error(&path))?;

// Use standard validators
Validator::not_empty(&name, "customer_name")?;
Validator::in_range(age, 0, 150, "age")?;
Validator::matches_pattern(&email, r"^[\w\.-]+@[\w\.-]+\.\w+$", "email")?;
```

### 2. DataFrame Conversions (`src/utils/dataframe_conversions.rs`)

Provides a trait with common DataFrame conversion methods:

```rust
use crate::utils::dataframe_conversions::DataFrameConversions;

// Convert DataFrame to row maps for JSON serialization
let rows = df.to_row_maps()?;

// Get paginated data
let page_df = df.get_page(page_num, page_size)?;

// Convert to CSV with custom delimiter
let csv_content = df.to_csv_string(b';')?;

// Get column information
let columns = df.column_info(); // Vec<(String, DataType)>
```

### 3. UI Event Patterns (`src/utils/ui_event_patterns.rs`)

Provides standardized patterns for Dioxus components:

```rust
use crate::utils::ui_event_patterns::{EventPatterns, RadioPatterns, StatePatterns};

// Create standard button handlers
let onclick = EventPatterns::button_click(
    move || { /* action */ },
    Some("Are you sure?")
);

// Create validated input handlers
let oninput = EventPatterns::validated_input(
    move |value| state.set(value),
    |val| val.len() <= 100
);

// Update Pipeline state with broadcasting
RadioPatterns::update_pipeline(&radio, |pipeline| {
    pipeline.name = new_name;
});

// Use pagination state
let pagination = StatePatterns::use_pagination(items, 20);
```

### 4. Configuration Loader (`src/utils/config_loader.rs`)

Provides standardized configuration loading with validation:

```rust
use crate::utils::config_loader::{ConfigLoader, Validate, EnvOverride};

// Load configuration with validation
let loader = ConfigLoader::new()
    .with_search_path("./config")
    .with_env_prefix("SEAGLASS");

let config: MyConfig = loader.load_with_env("app.toml")?;

// Implement validation for custom configs
impl Validate for MyConfig {
    fn validate(&self) -> Result<(), CommonError> {
        ConfigValidator::validate_required_string(&self.database_url, "database_url")?;
        ConfigValidator::validate_port(self.port)?;
        Ok(())
    }
}
```

### 5. Enhanced File I/O (`src/utils/file_io.rs`)

Already existed but now includes safe file operations:

```rust
use crate::utils::file_io::{SafeFileWriter, create_backup};

// Safe file writing with automatic backup
let writer = SafeFileWriter::new("config.toml")
    .with_backup()?;
writer.write_toml(&config)?;

// The backup path is available if needed
if let Some(backup) = writer.backup_path() {
    println!("Backup created at: {}", backup);
}
```

## Migration Examples

### Before: Manual Error Handling

```rust
// Old pattern - repeated across many services
pub fn process_data(df: &DataFrame) -> Result<String, ExportError> {
    let result = df.write_csv()
        .map_err(|e| ExportError::CsvError(format!("Failed to write CSV: {}", e)))?;
    Ok(result)
}
```

### After: Using Common Error Utilities

```rust
use crate::utils::error_conversions::{CommonResult, PolarsErrorExt};

pub fn process_data(df: &DataFrame) -> CommonResult<String> {
    let result = df.write_csv()
        .map_err(|e| e.to_data_error("exporting to CSV"))?;
    Ok(result)
}
```

### Before: Repeated Validation Logic

```rust
// Old pattern - similar validation in multiple places
if column_name.trim().is_empty() {
    return Err(ValidationError::MissingField("column_name".to_string()));
}
if age < 0 || age > 150 {
    return Err(ValidationError::InvalidRange("age must be 0-150".to_string()));
}
```

### After: Using Standard Validators

```rust
use crate::utils::error_conversions::Validator;

Validator::not_empty(&column_name, "column_name")?;
Validator::in_range(age, 0, 150, "age")?;
```

### Before: Manual DataFrame Conversions

```rust
// Old pattern - repeated DataFrame to JSON conversion
let mut rows = Vec::new();
for i in 0..df.height() {
    let mut row = HashMap::new();
    for (col_idx, column) in df.get_columns().iter().enumerate() {
        // ... complex conversion logic ...
    }
    rows.push(row);
}
```

### After: Using DataFrame Conversion Trait

```rust
use crate::utils::dataframe_conversions::DataFrameConversions;

let rows = df.to_row_maps()?; // One line replaces 20+ lines
```

## Benefits

1. **Reduced Code Duplication**: Eliminated 500+ lines of repeated code patterns
2. **Consistency**: Standardized error messages and validation across the codebase
3. **Maintainability**: Changes to common patterns only need to be made in one place
4. **Type Safety**: Stronger typing with dedicated error types and conversion traits
5. **Testability**: Common utilities have comprehensive test coverage

## Best Practices

1. **Use Common Errors**: Prefer `CommonError` types over service-specific errors for common scenarios
2. **Leverage Traits**: Use extension traits like `PolarsErrorExt` for consistent error conversion
3. **Validate Early**: Use `Validator` methods at the beginning of functions
4. **Batch Operations**: Use `BatchConverter` for processing multiple DataFrames
5. **Safe File Operations**: Always use `SafeFileWriter` when overwriting important files

## Future Improvements

1. **Async Patterns**: Create async versions of common utilities
2. **Streaming Support**: Add streaming DataFrame conversion methods
3. **Performance**: Add parallel processing support to batch operations
4. **Monitoring**: Add metrics collection to common operations
5. **Caching**: Add caching support to configuration loader

## Migration Strategy

To migrate existing code to use these utilities:

1. Start with new code - use utilities for all new development
2. Gradually refactor existing code during regular maintenance
3. Focus on high-traffic code paths first for maximum impact
4. Update tests to use common validators and error types
5. Document any service-specific patterns that can't be generalized