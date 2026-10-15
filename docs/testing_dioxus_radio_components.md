# Testing Dioxus-Radio Components

This guide explains how to use the test harness for testing Dioxus components that use dioxus-radio for state management.

## Overview

The test harness provides:
- Isolated testing environment for stateful components
- Utilities for setting up radio state
- Event simulation capabilities
- Assertion helpers for component output
- Mock data generators

## Basic Usage

### 1. Simple Component Test

```rust
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use test_harness::*;

#[tokio::test]
async fn test_my_component() {
    // Define your component
    #[component]
    fn MyComponent() -> Element {
        let radio = use_radio::<AppState, AppChannel>(AppChannel::Update);
        let state = radio.read();
        
        rsx! {
            div {
                "Count: {state.count}"
            }
        }
    }
    
    // Create test harness with initial state
    let harness = DioxusRadioTestHarness::<AppState, AppChannel>::new(
        AppState { count: 42 },
        MyComponent
    );
    
    // Render and assert
    let html = harness.render().await;
    assertions::assert_contains(&html, "Count: 42");
}
```

### 2. Testing State Updates

```rust
#[tokio::test]
async fn test_state_mutations() {
    use radio_test_utils::*;
    
    // Create controlled radio environment
    let (mut radio, mut station) = create_test_radio::<AppState, AppChannel>();
    
    // Set initial state
    station.write(AppState { count: 0 });
    
    // Update state
    station.write_channel(AppChannel::Increment, |state| {
        state.count += 1;
    });
    
    // Verify update
    let state = radio.read();
    assert_eq!(state.count, 1);
}
```

### 3. Testing Component Interactions

```rust
#[tokio::test]
async fn test_button_click() {
    #[component]
    fn CounterComponent() -> Element {
        let mut radio = use_radio::<Counter, CounterChannel>(CounterChannel::Update);
        let state = radio.read();
        
        rsx! {
            button {
                id: "increment-btn",
                onclick: move |_| {
                    radio.write(|counter| counter.value += 1);
                },
                "Increment"
            }
            span { id: "count", "{state.value}" }
        }
    }
    
    let harness = DioxusRadioTestHarness::<Counter, CounterChannel>::new(
        Counter { value: 0 },
        CounterComponent
    );
    
    // Initial state
    let html = harness.render().await;
    assertions::assert_contains(&html, ">0<");
    
    // Simulate click
    harness.trigger_event(EventData::Click {
        element_id: "increment-btn".to_string(),
    }).await;
    
    // Verify update
    let updated = harness.render().await;
    assertions::assert_contains(&updated, ">1<");
}
```

## Advanced Testing Patterns

### 1. Component Test Builder

Use the `ComponentTestBuilder` for more complex test scenarios:

```rust
let builder = ComponentTestBuilder::new(
    initial_state,
    DataChannel::NodeCreated
);

// Test with updates
let (before, after) = builder.test_with_updates(
    MyComponent,
    |state| {
        state.add_item("new item");
    }
).await;

assert!(!before.contains("new item"));
assert!(after.contains("new item"));
```

### 2. Testing Multiple Radio Stations

```rust
#[component]
fn MultiRadioComponent() -> Element {
    let pipeline = use_radio::<Pipeline, DataChannel>(DataChannel::NodeCreated);
    let history = use_radio::<History, DataChannel>(DataChannel::AppHistory);
    
    rsx! {
        div {
            "Nodes: {pipeline.read().pipeline.len()}"
            "History: {history.read().entries.len()}"
        }
    }
}

// Test with multiple stations
let harness = DioxusRadioTestHarness::new_multi(vec![
    ("pipeline", Pipeline::with_default_node()),
    ("history", History::new()),
]);
```

### 3. Testing Async Components

```rust
#[component]
fn AsyncComponent() -> Element {
    let radio = use_radio::<DataState, DataChannel>(DataChannel::Update);
    let loading = use_signal(|| true);
    
    use_effect(move || {
        spawn(async move {
            // Simulate async data loading
            tokio::time::sleep(Duration::from_millis(100)).await;
            loading.set(false);
        });
    });
    
    rsx! {
        if loading() {
            div { "Loading..." }
        } else {
            div { "Data loaded" }
        }
    }
}

#[tokio::test]
async fn test_async_component() {
    let harness = create_test_harness(AsyncComponent);
    
    // Initial render shows loading
    let initial = harness.render().await;
    assert_contains(&initial, "Loading...");
    
    // Wait for async operation
    tokio::time::sleep(Duration::from_millis(150)).await;
    
    // Re-render shows loaded state
    let loaded = harness.render().await;
    assert_contains(&loaded, "Data loaded");
}
```

## Assertion Helpers

### Basic Assertions

```rust
// Check for text content
assertions::assert_contains(&html, "Expected text");

// Check for pattern match
assertions::assert_matches_pattern(&html, r"Count: \d+");

// Check element exists with attributes
assertions::assert_element_exists(&html, "button", &[
    ("id", "submit-btn"),
    ("class", "primary"),
]);
```

### Custom Assertions

```rust
fn assert_node_count(html: &str, expected: usize) {
    let pattern = format!(r"Total nodes: {}", expected);
    assertions::assert_matches_pattern(html, &pattern);
}

fn assert_transformation_present(html: &str, transform_type: &str) {
    assertions::assert_contains(html, &format!(">{}<", transform_type));
}
```

## Mock Data Helpers

```rust
use test_harness::mocks::*;

// Create test data
let pipeline = create_mock_pipeline();
let history = create_mock_history();

// Custom mock builders
fn create_pipeline_with_nodes(count: usize) -> Pipeline {
    let mut pipeline = Pipeline::new();
    for i in 0..count {
        pipeline.add_node(Node::new(
            &format!("node-{}", i),
            &format!("Node {}", i)
        ));
    }
    pipeline
}
```

## Testing Best Practices

1. **Isolate State**: Each test should have its own radio state
2. **Use Descriptive IDs**: Add test-specific IDs to elements for easy selection
3. **Test User Flows**: Simulate real user interactions
4. **Verify Side Effects**: Check that state updates propagate correctly
5. **Clean Up**: Ensure tests don't affect each other

## Common Patterns

### Testing Form Components

```rust
#[tokio::test]
async fn test_form_submission() {
    let harness = create_test_harness(FormComponent);
    
    // Fill form
    harness.trigger_event(EventData::Input {
        element_id: "name-input".to_string(),
        value: "Test User".to_string(),
    }).await;
    
    // Submit
    harness.trigger_event(EventData::Click {
        element_id: "submit-btn".to_string(),
    }).await;
    
    // Verify
    let result = harness.render().await;
    assert_contains(&result, "Form submitted: Test User");
}
```

### Testing Lists and Iterations

```rust
#[tokio::test]
async fn test_list_rendering() {
    let items = vec!["Item 1", "Item 2", "Item 3"];
    let state = AppState { items };
    
    let harness = create_test_harness_with_state(state, ListComponent);
    let html = harness.render().await;
    
    // Verify all items rendered
    for item in &state.items {
        assert_contains(&html, item);
    }
    
    // Verify correct count
    assert_matches_pattern(&html, r#"data-count="3""#);
}
```

## Debugging Tests

Enable debug output:

```rust
// In your test
std::env::set_var("TEST_DEBUG", "1");

// The harness will log:
// - Rendered HTML
// - State changes
// - Event triggers
```

View rendered HTML:

```rust
let html = harness.render().await;
println!("Rendered HTML:\n{}", html);
```

## Limitations

1. **Event Routing**: Complex event bubbling may not work exactly as in browser
2. **Async Effects**: May need manual waits for async operations
3. **Browser APIs**: DOM APIs are not available in tests
4. **Styles**: CSS styles are not computed in SSR tests

## Future Improvements

- Integration with browser testing (Playwright/Selenium)
- Visual regression testing
- Performance benchmarks
- State timeline recording