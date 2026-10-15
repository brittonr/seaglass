# UI Testing Infrastructure for Seaglass

This document describes the UI testing infrastructure for Dioxus components in Seaglass.

## Overview

The UI testing infrastructure provides comprehensive testing utilities for Dioxus components that use `dioxus-radio` for state management. It includes:

1. **Test Harnesses** - For rendering and asserting on component output
2. **Mock State Management** - For testing Radio-based components
3. **Assertion Helpers** - For common UI testing scenarios
4. **Integration Testing** - For testing component interactions

## Test Harness Types

### 1. Basic Test Harness (`TestHarness<T>`)

For simple components without Radio state:

```rust
let mut harness = TestHarness::new(|| {
    rsx! {
        Button { text: "Click me!" }
    }
});

let html = harness.render();
assert!(harness.contains_text("Click me!"));
assert!(harness.has_class("button"));
```

### 2. Radio Test Harness (`RadioTestHarness<State, Channel>`)

For components using single Radio station:

```rust
let mut harness = RadioTestHarness::<Pipeline, DataChannel>::new(
    Pipeline::with_default_node(),
    MyComponent
);

// Update state
harness.update_state(|pipeline| {
    pipeline.add_node(Node::new("New Node"));
});

let html = harness.render();
```

### 3. Multi-Radio Test Harness (`MultiRadioTestHarness`)

For components using multiple Radio stations:

```rust
let stations = vec![
    StationInit::Pipeline(pipeline),
    StationInit::CommandHistory(history),
];

let mut harness = MultiRadioTestHarness::new(stations, MyComponent);
```

## Testing Patterns

### Component Rendering Tests

```rust
#[test]
fn test_component_renders_correctly() {
    #[component]
    fn TestComponent(text: String) -> Element {
        rsx! {
            div { class: "test-component",
                h1 { "{text}" }
            }
        }
    }
    
    let mut harness = TestHarness::new(|| {
        rsx! { TestComponent { text: "Hello" } }
    });
    
    assert!(harness.contains_text("Hello"));
    assert!(harness.has_class("test-component"));
}
```

### State Management Tests

```rust
#[test]
fn test_component_state_updates() {
    #[component]
    fn Counter() -> Element {
        let mut radio = use_radio::<i32, DataChannel>(DataChannel::NodeCreated);
        
        rsx! {
            div { "Count: {radio.read()}" }
        }
    }
    
    let mut harness = RadioTestHarness::<i32, DataChannel>::new(0, Counter);
    
    // Initial state
    assert!(harness.render().contains("Count: 0"));
    
    // Update state
    harness.update_state(|count| *count = 5);
    assert!(harness.render().contains("Count: 5"));
}
```

### Conditional Rendering Tests

```rust
#[test]
fn test_conditional_rendering() {
    #[component]
    fn ConditionalView(show: bool) -> Element {
        rsx! {
            div {
                if show {
                    p { "Visible content" }
                }
            }
        }
    }
    
    // Test with show=true
    let mut harness = TestHarness::new(|| {
        rsx! { ConditionalView { show: true } }
    });
    assert!(harness.contains_text("Visible content"));
    
    // Test with show=false
    let mut harness = TestHarness::new(|| {
        rsx! { ConditionalView { show: false } }
    });
    assert!(!harness.contains_text("Visible content"));
}
```

### List Rendering Tests

```rust
#[test]
fn test_list_rendering() {
    #[component]
    fn ItemList(items: Vec<String>) -> Element {
        rsx! {
            ul {
                for item in items {
                    li { key: "{item}", "{item}" }
                }
            }
        }
    }
    
    let items = vec!["Item 1", "Item 2", "Item 3"]
        .into_iter()
        .map(String::from)
        .collect();
    
    let mut harness = TestHarness::new(move || {
        rsx! { ItemList { items: items.clone() } }
    });
    
    assert_eq!(harness.count_elements("li"), 3);
}
```

## Assertion Helpers

The test harness provides several built-in assertion methods:

- `contains_text(text)` - Check if rendered HTML contains text
- `has_class(class)` - Check if any element has the specified class
- `count_elements(tag)` - Count elements with a specific tag name
- `render_pretty()` - Get formatted HTML for snapshot testing

Additional assertion functions in `assertions` module:
- `assert_contains_text(html, text)`
- `assert_has_class(html, class)`
- `assert_element_count(html, tag, count)`

## Best Practices

1. **Use Stable Keys** - Always use stable keys (IDs) instead of indices for lists
2. **Test State Changes** - Test how components react to state updates
3. **Test Edge Cases** - Empty states, error states, loading states
4. **Mock External Dependencies** - Use mock Radio implementations when needed
5. **Keep Tests Focused** - Test one aspect of component behavior per test

## Running Tests

```bash
# Run all UI tests
cargo test --test component_tests
cargo test --test ui_integration_tests

# Run specific test
cargo test test_component_renders_correctly

# Run with output
cargo test -- --nocapture
```

## Adding New Tests

1. Create a test file in `tests/` directory
2. Import the test harness: `mod test_harness;`
3. Write tests using the patterns above
4. Ensure components are properly isolated

## Future Improvements

1. **Snapshot Testing** - Integration with `insta` crate for snapshot testing
2. **Event Simulation** - Ability to simulate user interactions (clicks, input)
3. **Async Component Testing** - Support for testing async components
4. **Visual Regression Testing** - Screenshot comparison for visual components
5. **Performance Testing** - Measure render times and re-render counts