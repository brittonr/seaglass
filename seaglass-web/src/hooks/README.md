# Custom Hooks

This module provides reusable hooks for Dioxus components to reduce boilerplate and improve consistency.

## `use_pipeline_radios`

A custom hook that consolidates the common pattern of setting up both Pipeline and CommandHistory radios.

### Problem

Across 22+ components in the codebase, we repeatedly see this pattern:

```rust
let global_radio = use_radio::<Pipeline, DataChannel>(DataChannel::NodeCreated);
let command_history_radio = use_radio::<CommandHistory, DataChannel>(DataChannel::NodeCreated);
```

### Solution

The `use_pipeline_radios` hook simplifies this to:

```rust
let (global_radio, command_history_radio) = use_pipeline_radios();
```

### Usage Examples

#### In a component that reads state:
```rust
#[component]
pub fn MyComponent() -> Element {
    let (global_radio, command_history_radio) = use_pipeline_radios();
    
    let pipeline_state = global_radio.read();
    // Use the state...
}
```

#### In a component that modifies state:
```rust
#[component]
pub fn MyComponent() -> Element {
    let (mut global_radio, mut command_history_radio) = use_pipeline_radios_mut();
    
    // Can now execute commands
    execute_command(command, &mut global_radio, &mut command_history_radio);
}
```

### Migration Guide

To migrate existing components:

1. Add the import: `use crate::hooks::use_pipeline_radios;`
2. Replace the two `use_radio` calls with: `let (global_radio, command_history_radio) = use_pipeline_radios();`
3. If the component needs mutable radios, use `use_pipeline_radios_mut()` instead
4. Remove any now-unused imports

### Components Updated

The following components have been updated to use this hook as examples:
- `src/components/dtables.rs`
- `src/components/transformationlist.rs`
- `src/flow.rs`
- `src/components/node_list.rs`
- `src/main.rs`

### Future Work

The remaining 17+ components can be gradually migrated to use this hook, reducing code duplication and making future changes to radio setup easier.