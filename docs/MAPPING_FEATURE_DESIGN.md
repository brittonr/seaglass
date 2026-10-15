# Seaglass Mapping Document Feature Design

## Overview

The mapping document feature enables users to define field-level data transformations between source and destination schemas using declarative configuration files. This feature integrates with both the visual UI editor and CLI for flexible data mapping workflows.

## Core Concepts

### 1. Mapping Document Structure

Mapping documents use TOML format (consistent with existing pipeline configuration) and support JSON Schema validation:

```toml
# mapping.toml
[metadata]
name = "Customer Data Mapping"
version = "1.0"
description = "Maps CRM data to warehouse schema"

[source]
format = "csv"
schema = "schemas/crm_export.json"  # Optional JSON Schema reference

[target]  
format = "parquet"
schema = "schemas/warehouse_customer.json"  # Optional JSON Schema reference

[[mappings]]
source_field = "cust_id"
target_field = "customer_id"
transform = "none"

[[mappings]]
source_field = "full_name"
target_field = "first_name"
transform = "split"
params = { delimiter = " ", index = 0 }

[[mappings]]
source_field = "full_name"
target_field = "last_name"
transform = "split"
params = { delimiter = " ", index = 1 }

[[mappings]]
source_field = "phone"
target_field = "phone_normalized"
transform = "regex_replace"
params = { pattern = "[^0-9]", replacement = "" }

[[mappings]]
source_field = "status"
target_field = "is_active"
transform = "value_map"
params = { 
    mappings = { "active" = true, "inactive" = false },
    default = false
}

[[mappings]]
source_field = "created_date"
target_field = "created_at"
transform = "date_format"
params = { from_format = "%m/%d/%Y", to_format = "%Y-%m-%d" }

[validation]
on_error = "skip"  # skip, fail, or default
validation_rules = [
    { field = "customer_id", rule = "not_null" },
    { field = "email", rule = "regex", pattern = "^[\\w.-]+@[\\w.-]+\\.\\w+$" }
]
```

### 2. Transform Types

Built-in transforms aligned with existing Seaglass transformation categories:

- **Direct**: `none` - Direct 1:1 mapping
- **String**: `split`, `concat`, `upper`, `lower`, `trim`, `substring`
- **Numeric**: `round`, `multiply`, `add`, `convert_type`
- **DateTime**: `date_format`, `extract_component`, `timezone_convert`
- **Conditional**: `value_map`, `conditional`, `coalesce`
- **Regex**: `regex_replace`, `regex_extract`
- **Type**: `cast`, `parse_json`, `stringify`

### 3. Integration Architecture

```
┌─────────────────┐     ┌──────────────────┐     ┌────────────────┐
│  Mapping Doc    │────▶│ Mapping Parser   │────▶│ Transformation │
│   (TOML/JSON)   │     │     Module       │     │    Registry    │
└─────────────────┘     └──────────────────┘     └────────────────┘
                                 │                         │
                                 ▼                         ▼
                        ┌──────────────────┐     ┌────────────────┐
                        │  Validation      │     │  Polars Expr   │
                        │    Engine        │     │   Generation   │
                        └──────────────────┘     └────────────────┘
```

## Implementation Plan

### Phase 1: Core Infrastructure

1. **Mapping Document Schema** (`src/mapping/schema.rs`)
   - Rust structs for mapping document representation
   - Serde serialization/deserialization
   - JSON Schema validation support

2. **Parser Module** (`src/mapping/parser.rs`)
   - TOML/JSON parsing with detailed error messages
   - Schema validation against JSON Schema
   - Mapping validation (field existence, transform compatibility)

3. **Transformation Generator** (`src/mapping/transform_generator.rs`)
   - Convert mapping definitions to Seaglass transformations
   - Generate Polars expressions for each mapping
   - Handle complex mappings (multiple sources to one target)

### Phase 2: Execution Engine

1. **Mapping Executor** (`src/mapping/executor.rs`)
   - Execute mappings within pipeline context
   - Handle field dependencies and ordering
   - Support for lazy evaluation

2. **Registry Integration** (`src/transformations/implementations/data_ops/mapping.rs`)
   - New `MappingTransformation` implementing `TransformationRegistry`
   - Load and execute mapping documents
   - Cache parsed mappings for performance

### Phase 3: UI Components

1. **Mapping Editor Component** (`src/ui/components/mapping_editor.rs`)
   - Visual drag-and-drop field mapping
   - Transform selection and parameter configuration
   - Live preview with sample data

2. **Schema Viewer** (`src/ui/components/schema_viewer.rs`)
   - Side-by-side source/target schema display
   - Field type indicators and validation status
   - Search and filter capabilities

3. **Mapping Import/Export** (`src/ui/components/mapping_io.rs`)
   - Import from CSV mapping tables
   - Export to TOML/JSON formats
   - Template generation from schemas

### Phase 4: CLI Support

1. **CLI Commands** (`src/cli/commands/mapping.rs`)
   ```bash
   # Validate mapping document
   seaglass mapping validate -m mapping.toml
   
   # Generate mapping template from schemas
   seaglass mapping generate -s source.json -t target.json -o mapping.toml
   
   # Execute mapping
   seaglass mapping execute -m mapping.toml -i data.csv -o output.parquet
   
   # Convert mapping formats
   seaglass mapping convert -i mapping.csv -o mapping.toml
   ```

2. **Pipeline Integration**
   - Support mapping documents as pipeline nodes
   - Reference mappings in pipeline TOML files

### Phase 5: Advanced Features

1. **Mapping Composition**
   - Reference and combine multiple mapping documents
   - Override specific mappings
   - Conditional mapping application

2. **Performance Optimization**
   - Compile mappings to optimized Polars expressions
   - Parallel mapping execution for independent fields
   - Memory-efficient streaming for large datasets

3. **Validation and Testing**
   - Dry-run mode with sample data
   - Mapping coverage reports
   - Unit test generation for mappings

## Technical Considerations

### 1. Memory Management
- Use lazy evaluation for all mapping operations
- Stream processing for large files
- Configurable memory budgets per mapping

### 2. Error Handling
- Detailed error messages with line/column information
- Suggested fixes for common issues
- Validation warnings for potential data loss

### 3. Performance
- Cache compiled mappings
- Optimize expression generation
- Minimize data copies during transformation

### 4. Extensibility
- Plugin system for custom transforms
- User-defined functions in mappings
- External transform libraries

## Example Use Cases

### 1. Simple CSV Column Rename
```toml
[[mappings]]
source_field = "First Name"
target_field = "first_name"

[[mappings]]
source_field = "Last Name"
target_field = "last_name"
```

### 2. Complex JSON Transformation
```toml
[[mappings]]
source_field = "$.customer.address"
target_field = "address_full"
transform = "json_path"
params = { flatten = true }
```

### 3. Multi-Source Aggregation
```toml
[[mappings]]
source_field = ["street", "city", "state", "zip"]
target_field = "full_address"
transform = "concat"
params = { separator = ", " }
```

## Benefits

1. **Declarative**: Define mappings without code
2. **Reusable**: Share mappings across projects
3. **Versionable**: Track mapping changes in git
4. **Testable**: Validate mappings before execution
5. **Visual**: Edit mappings in UI or text
6. **Performant**: Leverages Polars lazy evaluation