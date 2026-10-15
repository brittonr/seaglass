# Understanding dioxus-logger Terminal Output Issues

## The Problem

When running `dx serve`, you're not seeing logs in the terminal because dioxus-logger behaves differently for web (WASM) targets vs native targets:

- **Web/WASM targets**: Logs are sent to the browser console via `tracing_wasm`
- **Native targets**: Logs are sent to stdout/terminal via `tracing_subscriber`

Since `dx serve` builds for the web target (wasm32-unknown-unknown), all logs from dioxus-logger are routed to the browser console, not the terminal.

## Technical Details

### How dioxus-logger Works

From the dioxus-logger source code:

```rust
// For WASM targets
#[cfg(target_arch = "wasm32")]
pub fn init(level: Level) -> Result<(), SetGlobalDefaultError> {
    console_error_panic_hook::set_once();
    let mut wasm_layer = WASMLayer::new(
        WASMLayerConfigBuilder::new()
            .set_max_level(level)
            .build(),
    );
    // ... configures tracing for browser console
}

// For native targets
#[cfg(not(target_arch = "wasm32"))]
pub fn init(level: Level) -> Result<(), SetGlobalDefaultError> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(level)
        .finish();
    // ... configures tracing for terminal output
}
```

### Current Implementation in Seaglass

In `src/services/app_controller.rs`:
```rust
dioxus_logger::init(log_level).expect("Failed to initialize logger");
```

This initializes the logger, but when compiled for WASM (which `dx serve` does), logs only go to the browser console.

## Solutions

### 1. View Logs in Browser Console (Immediate Solution)

Open your browser's developer tools (F12) and check the Console tab. All your `tracing::info!`, `tracing::debug!`, etc. calls will appear there.

### 2. Use a Custom Logger for Dual Output (Advanced Solution)

Create a custom logging solution that outputs to both browser console and a server endpoint that prints to terminal:

```rust
// src/services/dual_logger.rs
use tracing::{Level, Subscriber};
use tracing_subscriber::prelude::*;

pub fn init_dual_logger(level: Level) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_arch = "wasm32")]
    {
        // For WASM: Set up browser console logging
        console_error_panic_hook::set_once();
        
        // Create WASM layer for browser console
        let wasm_layer = tracing_wasm::WASMLayer::new(
            tracing_wasm::WASMLayerConfigBuilder::new()
                .set_max_level(level)
                .build(),
        );
        
        // Create custom layer that sends logs to a server endpoint
        let server_layer = create_server_logging_layer(level);
        
        let subscriber = tracing_subscriber::registry()
            .with(wasm_layer)
            .with(server_layer);
            
        tracing::subscriber::set_global_default(subscriber)?;
    }
    
    #[cfg(not(target_arch = "wasm32"))]
    {
        // For native: Use standard terminal output
        let subscriber = tracing_subscriber::FmtSubscriber::builder()
            .with_max_level(level)
            .finish();
        tracing::subscriber::set_global_default(subscriber)?;
    }
    
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn create_server_logging_layer(level: Level) -> impl Layer<Registry> {
    // Implementation would send logs to a server endpoint
    // that prints them to the terminal
    todo!("Implement server logging layer")
}
```

### 3. Use Environment Variables (Partial Solution)

For the CLI binary, you can control logging with `RUST_LOG`:

```bash
RUST_LOG=debug cargo run -p seaglass-cli --bin seaglass-cli -- --pipeline pipeline.ncl --input input.csv --output output.csv --verbose --log-file target/debug-run.log
```

But this doesn't affect the web app served by `dx serve`.

### 4. Alternative: Use Native Development Mode

For development where you need terminal logs, you could:

1. Create a native desktop target configuration
2. Use conditional compilation to run as a desktop app during development
3. Switch to web target for production builds

## Recommendations

1. **For Development**: Use browser developer tools to view logs. This is the standard approach for web development.

2. **For Debugging**: Add conditional debug output that can be toggled:
   ```rust
   #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
   println!("Debug: {}", message);
   ```

3. **For Production**: Keep using dioxus-logger as-is, since browser console logging is appropriate for web apps.

4. **For Advanced Needs**: Implement a custom logging solution that sends logs to a server endpoint if you absolutely need terminal output from the web app.

## Related Issues

- [DioxusLabs/dioxus#3653](https://github.com/DioxusLabs/dioxus/issues/3653) - Server logs not printing in dx cli
- [DioxusLabs/dioxus#2176](https://github.com/DioxusLabs/dioxus/issues/2176) - dx serve output clarity issues

This is a known limitation of web development - when running in the browser, you don't have direct access to the terminal that launched the development server.