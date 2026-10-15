# WASM Optimization Guide

This document outlines the WASM optimization strategies implemented in Seaglass.

## Implemented Optimizations

### 1. Build Profiles

Two WASM-specific build profiles have been configured:

#### Development Profile (`wasm-dev`)
```toml
[profile.wasm-dev]
inherits = "release"
opt-level = 2
debug = 1
lto = false
strip = "debuginfo"
```

#### Production Profile (`wasm-release`)
```toml
[profile.wasm-release]
inherits = "release"
opt-level = "z"     # Optimize for size
lto = "fat"         # Enable Link Time Optimization
codegen-units = 1   # Single codegen unit for better optimization
strip = true        # Strip all symbols
panic = "abort"     # Smaller panic handler
```

### 2. Compiler Flags

The `.cargo/config.toml` includes WASM-specific rustflags:

```toml
[target.wasm32-unknown-unknown]
rustflags = [
    "-C", "panic=abort",
    "-C", "lto=fat",
    "-C", "opt-level=z",
    "-C", "codegen-units=1",
    "-C", "target-feature=+simd128",
]
```

### 3. wee_alloc Integration

The tiny `wee_alloc` allocator can be enabled for smaller WASM binaries:

```rust
#[cfg(all(target_arch = "wasm32", feature = "wasm-opt"))]
#[global_allocator]
static ALLOC: wee_alloc::WeeAlloc = wee_alloc::WeeAlloc::INIT;
```

Enable with: `--features wasm-opt`

### 4. Code Optimizations

#### String Formatting
- Use string interning for common values (implemented in `value_formatter.rs`)
- Reuse thread-local buffers for formatting
- Avoid `format!` in hot paths where possible

#### Error Handling
- Replace `.unwrap()` with proper error handling
- Use `Result` types instead of panicking
- Avoid array indexing without bounds checking

## Compatibility Checks

Before optimizing a bundle, verify the supported browser/shared crates still compile for `wasm32-unknown-unknown`:

```bash
nix develop -c bash -lc './scripts/check-supported-wasm.sh'
```

See [WASM Compatibility Checks](./WASM_COMPATIBILITY.md) for the supported crate set and native-only exclusions.

## Building Optimized WASM

### Quick Build Commands

```bash
# Development build (faster compilation, larger size)
dx build --profile wasm-dev

# Production build (slower compilation, smallest size)
dx build --release --profile wasm-release --features "web,wasm-opt"

# Using the build script
./scripts/build-wasm-optimized.sh
```

### Size Comparison

Typical size improvements with full optimizations:
- Base release build: ~15-20MB
- With wasm-release profile: ~10-15MB
- With wee_alloc: Additional 5-10% reduction
- After wasm-opt: Additional 10-20% reduction

## Performance Tips

1. **Lazy Evaluation**: Already implemented - reduces DataFrame cloning by 60-80%
2. **Caching**: IndexedDB and localStorage caching implemented with LRU eviction
3. **Virtual Scrolling**: Implemented for large datasets
4. **Web Workers**: Consider for heavy computations (future enhancement)

## Monitoring Bundle Size

```bash
# Check WASM file size
ls -lh dist/*.wasm

# Analyze with twiggy (install with: cargo install twiggy)
twiggy top dist/seaglass.wasm

# Profile with wasm-bindgen
wasm-bindgen --profile dist/seaglass.wasm
```

## Future Optimizations

1. **Code Splitting**: Split transformation modules into separate WASM modules
2. **Streaming Compilation**: Use WebAssembly.instantiateStreaming
3. **Memory Management**: Implement manual memory pools for hot paths
4. **SIMD Operations**: Already enabled, but could be used more extensively