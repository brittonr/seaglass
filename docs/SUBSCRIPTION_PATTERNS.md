# Dioxus-Radio Subscription Patterns in Seaglass

This document outlines the subscription patterns used throughout the Seaglass codebase for state management with dioxus-radio.

## Overview

Seaglass uses dioxus-radio for global state management with a channel-based subscription system. Components can subscribe to specific channels to receive updates when relevant state changes occur.

## Key Concepts

### 1. Radio Stations
- **Pipeline**: Main application state containing nodes, transformations, and data
- **CommandHistory**: Tracks all commands for undo/redo functionality
- **ThemeState**: Manages UI theme preferences

### 2. Data Channels
Components subscribe to specific channels to filter which updates trigger re-renders:
- `NodeCreated` - General broadcast channel (most components use this)
- `NodeUpdated` - Node data changes
- `NodeRemoved` - Node deletions
- `TransformationUpdated` - Transformation changes
- `ExecutionComplete` - Pipeline execution results
- Other specialized channels for specific events

## Subscription Patterns

### Pattern 1: Using Hook Helpers

The most common pattern uses helper hooks from `src/hooks/use_pipeline_radios.rs`:

```rust
// For general components that need all updates
let (global_radio, command_history_radio) = use_pipeline_radios();

// For components showing node data
let (global_radio, command_history_radio) = use_node_data_radios();

// For transformation-focused components
let (global_radio, command_history_radio) = use_transformation_radios();
```

### Pattern 2: Direct use_radio

For specialized needs, components can subscribe directly:

```rust
let radio = use_radio::<Pipeline, DataChannel>(DataChannel::ExecutionComplete);
```

### Pattern 3: Radio as Props

⚠️ **Important**: Receiving Radio as props does NOT automatically subscribe to updates!

```rust
// Parent component
let radio = use_radio::<Pipeline, DataChannel>(DataChannel::NodeCreated);

// Child component - Won't re-render on state changes!
#[component]
fn Child(radio: Radio<Pipeline, DataChannel>) -> Element {
    // This component only re-renders when parent re-renders
}
```

## Component-Specific Patterns

### Dtables Component
- **Hook**: `use_node_data_radios()`
- **Channel**: `NodeCreated` (general updates)
- **Purpose**: Display node data tables, re-render when any pipeline state changes

### TransformationList Components
- **Hook**: `use_transformation_radios()`
- **Channel**: `NodeCreated` (general updates)
- **Purpose**: Show transformation UI, update when transformations or nodes change

### Flow View
- **Hook**: `use_pipeline_radios()`
- **Channel**: `NodeCreated`
- **Purpose**: Visual pipeline editor, needs all state updates

### NodeComp
- **Hook**: `use_pipeline_radios()`
- **Channel**: `NodeCreated`
- **Purpose**: Individual node display, updates on any pipeline change

## Best Practices

### 1. Avoid Memoization with State Reads
❌ **Bad**: Reading state inside memos prevents proper subscriptions
```rust
let data = use_memo(move || {
    let state = radio.read();
    state.some_value.clone()
});
```

✅ **Good**: Read state directly
```rust
let state = radio.read();
let data = state.some_value.clone();
```

### 2. Choose the Right Channel
- Use `NodeCreated` for components that need all updates
- Use specific channels (e.g., `TransformationUpdated`) for focused components
- Consider performance implications of broad subscriptions

### 3. Minimize Cloning
- `SharedDataFrame` is already Arc/Rc wrapped - cloning is cheap
- Consider using references for short-lived values
- Use `Cow<'_, str>` for strings that are sometimes modified

### 4. State Updates
State changes happen through the command pattern:
```rust
let mut pipeline = radio.write();
pipeline.selected_node_id = Some(node_id);
// Drop automatically triggers broadcast to all subscribers
```

## Common Issues and Solutions

### Issue: Component Not Re-rendering
**Symptoms**: State changes but UI doesn't update

**Solutions**:
1. Ensure component uses `use_radio` hook (not just props)
2. Check subscription channel matches update channel
3. Remove problematic memoization
4. Verify state is actually changing (PartialEq implementation)

### Issue: Excessive Re-renders
**Symptoms**: Component renders too frequently

**Solutions**:
1. Use more specific subscription channels
2. Add proper memoization for expensive computations
3. Use signals for local state that doesn't need global broadcast

## Migration Guide

When updating components to use proper subscription patterns:

1. Replace memo + clone patterns with direct state reads
2. Use appropriate hook helpers instead of direct `use_radio`
3. Remove unnecessary string/vec cloning
4. Document which channel the component subscribes to