# Dioxus 0.6 Logger Terminal Output Solution

## The Problem

When running `dx serve` with Dioxus 0.6, logs appear in the browser console but NOT in the terminal. This is because:

1. `dioxus-logger` uses different backends based on the compilation target:
   - **WASM (web)**: Uses `tracing-wasm` → outputs to browser console
   - **Native**: Uses `tracing-subscriber` → outputs to terminal

2. Since `dx serve` compiles to WASM, all logs go to the browser console by default.

## Solutions

### Solution 1: Initialize Logger Explicitly (Recommended)

Update your `main.rs` to explicitly initialize the logger before `dioxus::launch()`:

```rust
fn main() {
    // Initialize debug system
    debug::init_debug_system();
    
    // Initialize logger explicitly
    #[cfg(debug_assertions)]
    let log_level = tracing::Level::DEBUG;
    #[cfg(not(debug_assertions))]
    let log_level = tracing::Level::INFO;
    
    dioxus_logger::init(log_level).expect("Failed to initialize logger");
    
    // Test that logging works
    tracing::info!("🚀 Seaglass starting - logger initialized");
    
    // Initialize application
    AppController::initialize();

    // Launch the main application
    dioxus::launch(app);
}
```

### Solution 2: Use the Inline Stack Traces Feature

Dioxus 0.6 includes an "Inline Stack Traces" feature that should capture WASM panics and logs and send them to your terminal. To enable it:

1. **Build with debug symbols**:
   ```bash
   dx serve --features debug
   ```

2. **Use verbosity controls while `dx serve` is running**:
   - Press `v` to enable verbose mode
   - Press `t` to enable trace mode

3. **Ensure you have the latest Dioxus CLI**:
   ```bash
   cargo install dioxus-cli --force
   dx --version  # Should be 0.6.x
   ```

### Solution 3: Test with the Logging Example

Create a test file to verify logging is working:

```rust
// test_logging.rs
use dioxus::prelude::*;

fn main() {
    // Initialize logger explicitly
    dioxus_logger::init(tracing::Level::TRACE).expect("Failed to init logger");
    
    // Test logging before launch
    tracing::info!("Starting application - this should appear in terminal");
    
    dioxus::launch(app);
}

fn app() -> Element {
    // These will only appear in browser console for WASM
    tracing::info!("App component rendering");
    tracing::debug!("Debug message from app");
    
    let mut count = use_signal(|| 0);
    
    rsx! {
        div {
            h1 { "Logging Test" }
            button {
                onclick: move |_| {
                    tracing::info!("Button clicked! Count: {}", count());
                    count += 1;
                },
                "Click me"
            }
        }
    }
}
```

The snippet is reference code, not a distributed Cargo example. Apply the logging setup to your application entrypoint and launch the web package with `dx serve --package seaglass-web`.

### Solution 4: Alternative Logger Initialization

If the above doesn't work, try using the new Dioxus 0.6 logger API:

```rust
fn main() {
    // Initialize logger before launch
    dioxus::logger::initialize_default();
    tracing::info!("Logs received!");
    
    // Your existing initialization
    debug::init_debug_system();
    AppController::initialize();
    
    dioxus::launch(app);
}
```

### Solution 5: Custom Terminal Forwarding (Advanced)

If none of the above solutions work, you can create a custom logging layer that forwards logs to a server endpoint. See `src/services/terminal_logger.rs` for an example implementation.

## Debugging Steps

1. **Check CLI version**:
   ```bash
   dx --version
   ```

2. **Run with maximum verbosity**:
   ```bash
   RUST_LOG=trace dx serve --features debug
   ```

3. **Check browser console**: Open DevTools (F12) to see if logs appear there

4. **Try native build**: Test if logging works in native mode:
   ```bash
   cargo run --features debug
   ```

## Known Issues

- [Issue #3653](https://github.com/DioxusLabs/dioxus/issues/3653): Server logs not printing in dx CLI
- This appears to be a known limitation/regression in Dioxus 0.6

## Workaround

For now, the most reliable approach is to:
1. Use the browser developer console for WASM logs
2. Add explicit `dioxus_logger::init()` before `dioxus::launch()`
3. Use the verbosity controls (`v` and `t` keys) in the CLI

The Dioxus team is aware of this issue, and it may be fixed in future releases.