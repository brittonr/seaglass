# Render Tracking Guide

The render tracking utility helps debug component re-renders in Seaglass applications by providing detailed information about when and why components render.

## Quick Start

```rust
use seaglass::utils::render_tracker::*;

#[component]
fn MyComponent() -> Element {
    let render_info = use_render_tracker("MyComponent", None);
    
    rsx! {
        div {
            // Component UI...
            if cfg!(feature = "debug") {
                p { "Render count: {render_info.count}" }
            }
        }
    }
}
```

## Features

### Basic Render Tracking

Track renders with automatic initial/subsequent detection:

```rust
let render_info = use_render_tracker("ComponentName", None);
// First render: trigger = Initial
// Subsequent renders: trigger = Unknown (unless specified)
```

### Radio Channel Tracking

Track renders triggered by dioxus-radio state updates:

```rust
let radio = use_radio::<Pipeline, DataChannel>(DataChannel::NodeCreated);
let render_info = use_render_tracker_with_radio("ComponentName", DataChannel::NodeCreated);
```

### State Update Tracking

Track renders triggered by state changes:

```rust
let mut count = use_signal(|| 0);
let render_info = use_render_tracker_with_state("ComponentName", "count signal");
```

### Props Change Tracking

Track renders triggered by prop changes:

```rust
#[component]
fn MyComponent(node_id: String) -> Element {
    let render_info = use_render_tracker_with_props("MyComponent", "node_id changed");
    // ...
}
```

### Advanced Tracking

Track renders with additional debugging information:

```rust
let tracker = use_advanced_render_tracker(
    "ComponentName",
    Some(DataChannel::NodeUpdated),
    vec![
        ("prop1", "value1"),
        ("state", "active"),
    ]
);

// Log custom actions during the render
tracker.log_action("Data loaded", Some("100 rows"));
tracker.log_message("Processing complete");
```

## Convenience Macros

```rust
// Basic tracking with auto component name
track_render!();

// With custom name
track_render!("MyComponent");

// With trigger
track_render!("MyComponent", RenderTrigger::StateUpdate("count".to_string()));

// Specialized macros
track_render_radio!("MyComponent", DataChannel::NodeCreated);
track_render_state!("MyComponent", "user input");
track_render_props!("MyComponent", "id changed");
```

## Global Statistics

Get render statistics for all tracked components:

```rust
let stats = get_render_statistics();
for (component, count) in stats {
    println!("{}: {} renders", component, count);
}

// Reset counts
reset_render_counts(); // Reset all
reset_component_render_count("ComponentName"); // Reset specific
```

## Integration with Debug Mode

The render tracker integrates with Seaglass's debug feature flag:

```bash
# Enable debug mode with render tracking
dx serve --features debug

# Run without debug overhead
dx serve
```

When debug mode is enabled:
- Render information is logged via the debug system
- Extra debugging information is captured
- Performance impact is minimal

When debug mode is disabled:
- Tracking still counts renders (lightweight)
- No logging occurs
- Near-zero performance impact

## Best Practices

1. **Use specific triggers** - Provide meaningful trigger information:
   ```rust
   // Good
   use_render_tracker_with_radio("NodeList", DataChannel::NodeCreated);
   
   // Less informative
   use_render_tracker("NodeList", None);
   ```

2. **Track at component boundaries** - Add tracking to major components:
   ```rust
   // Track major UI sections
   use_render_tracker("Sidebar", None);
   use_render_tracker("MainContent", None);
   use_render_tracker("NodeEditor", None);
   ```

3. **Use advanced tracking for complex components**:
   ```rust
   let tracker = use_advanced_render_tracker(
       "ComplexComponent",
       Some(channel),
       vec![
           ("item_count", &items.len().to_string()),
           ("filter_active", &has_filter.to_string()),
       ]
   );
   ```

4. **Conditional debug UI** - Show render counts only in debug mode:
   ```rust
   if cfg!(feature = "debug") {
       div { class: "debug-info",
           "Renders: {render_info.count}"
       }
   }
   ```

## Example Output

When running with `--features debug`, you'll see logs like:

```
[INFO] UI/BasicComponent: Render #1 - Initial mount
[INFO] UI/RadioComponent: Render #2 - Radio channel: NodeCreated
[INFO] UI/StateComponent: Render #3 - State update: count signal
[INFO] UI/PropsComponent: Render #4 - Props changed: node_id changed
[INFO] UI/AdvancedComponent: Extra info: nodes: 5, selected: true
```

## Performance Considerations

- Render tracking has minimal overhead
- Counter storage is thread-safe but lightweight
- Debug logging only occurs with debug feature
- Production builds can include tracking without logging

## Troubleshooting Common Re-render Issues

1. **Unnecessary radio subscriptions** - Component subscribes to channels it doesn't need
2. **Props not memoized** - Large props cause re-renders even when unchanged
3. **State at wrong level** - Local state stored too high in component tree
4. **Missing keys in lists** - Causes full list re-renders

Use render tracking to identify these patterns and optimize accordingly.