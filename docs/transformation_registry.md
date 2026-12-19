# Transformation registry foundation

The Seaglass transformation registry is the shipped metadata and dispatch foundation for built-in transformations. It is not a production external plugin host.

For the broader plugin/provider support boundary, see [plugin-system-status.md](plugin-system-status.md).

## Current support status

| Surface | Status | Boundary |
| --- | --- | --- |
| Built-in transformation metadata | shipped | `TransformationMetadata` describes built-in operation names, categories, parameters, output modes, examples, and validation rules. |
| Transformation implementation trait | shipped | Implement built-in definitions with `seaglass_types::registry::TransformationDefinition`. `TransformationRegistry` remains a compatibility alias during migration. |
| Global built-in registry | shipped | `seaglass-transformations` initializes built-ins, rejects duplicate names and capacity overflow, and returns deterministic sorted lists. |
| Native/WASM metadata listing | shipped | Native and WASM registry metadata are kept deterministic and covered by parity tests. |
| Direct trait registration by downstream crates | compatibility-only | Internal Rust owners may add built-ins by implementing the trait and wiring initialization. This is not user plugin installation. |
| Provider ABI and source/sink endpoints | staged/shipped by slice | Backend-neutral ABI and selected local provider-boundary slices exist, but each provider family has its own capability and evidence boundary. |
| Dynamic external plugin loading | unsupported today | No public plugin host, dynamic loader, marketplace, or arbitrary untrusted-code execution surface is shipped. |

## Architecture

### Core components

1. **`TransformationMetadata`** describes a transformation's public metadata.
2. **`TransformationDefinition`** is the canonical trait for one transformation's metadata, execution-expression construction, and parameter validation.
3. **Global registry functions** register and retrieve built-in definitions.
4. **Category-based listing** groups transformations by type while preserving deterministic sort order.

### Key types

```rust
pub struct TransformationMetadata {
    pub name: String,
    pub category: TransformationCategory,
    pub description: String,
    pub parameters: Vec<ParameterDef>,
    pub output_modes: Vec<OutputMode>,
    pub examples: Vec<Example>,
    pub validation_rules: Vec<ValidationRule>,
}

pub trait TransformationDefinition: Send + Sync {
    fn metadata(&self) -> TransformationMetadata;
    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError>;
    fn validate_params(&self, params: &HashMap<String, String>) -> Result<(), ValidationError>;
}
```

## Adding or changing a built-in transformation

This guidance applies to repository-owned built-ins. It does not create a user-installable plugin path.

1. Implement `TransformationDefinition` in the owning transformation module.
2. Keep parameter parsing and validation explicit and fail-closed.
3. Register the definition from the built-in initialization path.
4. Add or update planner capability facts in `seaglass-registry-model/src/metadata/planner/capabilities.rs` when the transform affects streaming compatibility, materialization barriers, cross-node dependencies, cache replay safety, or provenance stability.
5. Add positive semantic tests and negative invalid-parameter, missing-column, or missing-capability tests.
6. Update native/WASM metadata parity when the transformation is exposed to browser metadata.

Example skeleton:

```rust
use crate::registry::*;
use polars::prelude::*;
use std::collections::HashMap;

pub struct MyTransformation;

impl TransformationDefinition for MyTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "MyTransform".to_string(),
            category: TransformationCategory::String,
            description: "Does something useful".to_string(),
            parameters: vec![ParameterDef {
                name: "param".to_string(),
                param_type: ParameterType::String,
                required: true,
                default_value: None,
                description: "Required parameter".to_string(),
                validation: None,
                ui_hint: UiHint::TextField,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: Vec::new(),
            validation_rules: Vec::new(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let param = args.params.get("param").ok_or_else(|| SchemaError::MissingParameter {
            transformation: "MyTransform".to_string(),
            parameter: "param".to_string(),
        })?;

        Ok(col(&args.column).str().replace_all(lit(param.clone()), lit("replacement"), true))
    }

    fn validate_params(&self, params: &HashMap<String, String>) -> Result<(), ValidationError> {
        if params.contains_key("param") {
            Ok(())
        } else {
            Err(ValidationError::MissingParameter("param".to_string()))
        }
    }
}
```

## Parameter metadata

The registry metadata supports string, number, integer, boolean, column, regex, date-format, and enum parameters. UI hints may describe text fields, number inputs, selects, text areas, date pickers, column selectors, regex builders, and checkboxes.

Metadata is documentation and UI input to the current built-in registry path. External plugin manifests and provider ABI metadata are separate staged surfaces described by the plugin-system status doc and Cairn specs.

## Unsupported by this registry doc

Current registry documentation must not be read as support for:

- arbitrary external plugin installation;
- dynamic WASM or native plugin loading;
- plugin marketplace workflows;
- public untrusted-code execution;
- ambient filesystem, network, credential, cache, clock, or random access for plugin code;
- Steel package loading or Steel-as-plugin-host behavior.

Those capabilities require separate plugin-host, policy, lockfile, conformance, and connector evidence changes before they can be documented as supported.
