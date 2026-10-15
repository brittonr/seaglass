# Validation Framework Migration Guide

## Overview

This document describes the migration from 8 separate validation services to a unified validation framework in Seaglass.

## What's Been Implemented

### 1. Repository Module (`src/validation_framework/rules/repository.rs`)

The repository module provides persistent storage for validation rules with two implementations:

- **FileRuleRepository**: File-based persistence with JSON storage and indexing
  - Stores rules as individual JSON files
  - Maintains an index for fast queries by tags, severity, etc.
  - Supports efficient querying without loading all rules

- **InMemoryRuleRepository**: Memory-only storage for testing and WASM builds

**Key Features:**
- Async API for all operations
- Query support with multiple criteria (tags, severity, enabled state, date ranges)
- Automatic index maintenance
- Cache layer for performance

### 2. Enhanced Rule Manager

The RuleManager now supports:
- Multiple repository backends via dependency injection
- File-based persistence with `RuleManager::with_file_storage(path)`
- In-memory storage (default) with `RuleManager::new()`

### 3. Framework Configuration

The ValidationFramework now accepts configuration:
```rust
let config = ValidationFrameworkConfig {
    rule_storage_path: Some(PathBuf::from("./validation_rules")),
};
let framework = ValidationFramework::with_config(config);
```

### 4. Column Validation Facade

Created a facade (`src/validation_framework/column/facade.rs`) to bridge the legacy column validation service with the new framework. This allows gradual migration without breaking existing code.

## Migration Status

### Completed ✅
1. **Repository Module**: Full implementation with file and in-memory backends
2. **Rule Persistence**: Rules can be saved, loaded, queried, and deleted
3. **Framework Configuration**: Support for configurable storage backends
4. **Column Validation Facade**: Bridge for legacy column validation service
5. **Tests**: Repository tests and facade tests

### Services Consolidated
The 8 services being consolidated are:
1. `column_validation_service` → Column module with facade ✅
2. `validation_template_service` → Templates module (existing)
3. `validation_rule_export_service` → Rules module (existing)
4. `validation_execution_service` → Execution module (existing)
5. `validation_report_service` → Reporting module (existing)
6. `cross_pipeline_validation_service` → Cross-pipeline module (existing)
7. `validation_export_service` → Reporting module (existing)
8. `advanced_validation_service` → Core types + execution engine (existing)

### Remaining Work
1. Complete migration of remaining services to use facades
2. Update all code that directly uses old services to use ValidationFramework
3. Remove legacy service implementations once migration is complete
4. Add more comprehensive integration tests

## Usage Examples

### Basic Usage
```rust
use seaglass::validation_framework::{
    ValidationFramework, ValidationFrameworkConfig, ValidationRule,
    ValidationRuleType, ValidationSeverity, DataQualityMetric,
};

// Create framework with file persistence
let config = ValidationFrameworkConfig {
    rule_storage_path: Some(PathBuf::from("./rules")),
};
let mut framework = ValidationFramework::with_config(config);

// Create and save a rule
let rule = ValidationRule {
    id: "rule_001".to_string(),
    name: "Data Quality Check".to_string(),
    // ... other fields
};
framework.rule_manager.save(rule).await?;

// Query rules by tag
let criteria = RuleQueryCriteria {
    tags: Some(vec!["critical".to_string()]),
    severity: Some(ValidationSeverity::Error),
    ..Default::default()
};
let rules = framework.rule_manager.query(criteria).await?;
```

### Using Column Validation Facade
```rust
use seaglass::validation_framework::column::ColumnValidationFacade;

let facade = ColumnValidationFacade::new();
let result = facade.validate_column_removal_detailed(
    &["column_to_remove"],
    &pipeline,
    &dataframe,
).await;

if result.has_errors() {
    // Handle validation errors
}
```

## Architecture Benefits

1. **Unified API**: Single entry point for all validation operations
2. **Pluggable Storage**: Easy to add new storage backends
3. **Better Testing**: Repository pattern enables easy mocking
4. **Performance**: Caching and indexing for faster operations
5. **Gradual Migration**: Facades allow incremental migration
6. **Type Safety**: Strong typing throughout the framework

## Next Steps

1. Create facades for remaining services
2. Update UI components to use ValidationFramework
3. Add monitoring and metrics to the framework
4. Implement additional storage backends (database, cloud)
5. Performance optimization for large rule sets