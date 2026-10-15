# WASM-Focused Service Architecture

This document describes the new concrete-type service architecture in SeaGlass, designed to be WASM-friendly while maintaining clean separation of concerns.

## Overview

The new `AppServices` struct provides a unified container for all application services using concrete types instead of trait objects. This approach:

- ✅ Eliminates `Arc<dyn Trait>` patterns that complicate WASM builds
- ✅ Provides platform-specific implementations without runtime overhead
- ✅ Maintains type safety and compile-time checks
- ✅ Simplifies dependency injection for testing

## Architecture

```rust
pub struct AppServices {
    pub cache: CacheService,
    pub storage: StorageService,
    pub file_operations: FileOperationsService,
    pub validation: ValidationService,
    pub config: ConfigService,
}
```

Each service is a concrete type with platform-specific implementations handled via conditional compilation.

## Service Descriptions

### CacheService
- Wraps the `UnifiedCache` for DataFrame caching
- Platform-aware: Uses localStorage in WASM, disk cache in native
- Provides statistics and management functions

### StorageService
- Key-value storage abstraction
- WASM: Uses browser localStorage
- Native: Uses file-based storage in platform-specific directories
- Supports any `Serialize`/`Deserialize` types

### FileOperationsService
- Handles file import/export operations
- Supports CSV, JSON, and Parquet formats
- Provides async operations for non-blocking UI

### ValidationService
- Comprehensive pipeline validation
- Rule-based validation system
- Report generation and export capabilities

### ConfigService
- Application configuration management
- WASM: Stores in localStorage
- Native: Uses TOML files in config directory
- Supports hierarchical configuration

## Usage Examples

### Basic Initialization

```rust
// Platform-specific initialization
#[cfg(target_arch = "wasm32")]
let services = AppServices::init_wasm()?;

#[cfg(not(target_arch = "wasm32"))]
let services = AppServices::init_native()?;
```

### Using the Builder Pattern

```rust
let services = AppServicesBuilder::new()
    .with_cache_config(CacheConfig {
        enable_caching: true,
        max_cache_size_mb: 512,
        ..Default::default()
    })
    .with_config_value("app_name", "SeaGlass")?
    .build()?;
```

### In Dioxus Components

For Dioxus applications, wrap services in `Rc<RefCell<>>` for interior mutability:

```rust
#[derive(Clone)]
struct AppState {
    services: Rc<RefCell<AppServices>>,
}

fn app() -> Element {
    let app_state = use_signal(|| {
        AppState::new().expect("Failed to initialize")
    });
    
    use_context_provider(|| app_state);
    
    // Use in components...
}
```

## Platform Considerations

### WASM Limitations
- Storage limited to ~10MB (localStorage)
- No file system access (use web APIs)
- Cache size limited to 4MB
- Async operations use `wasm-bindgen-futures`

### Native Advantages
- Unlimited storage (disk-based)
- Direct file system access
- Large cache sizes (1GB default)
- Full async runtime support

## Migration Guide

### From Trait Objects

Before:
```rust
let cache: Arc<dyn CacheProvider> = Arc::new(DefaultCacheProvider::new());
```

After:
```rust
let services = AppServices::new()?;
// Use services.cache directly
```

### From Multiple Services

Before:
```rust
let cache_service = CacheService::new();
let storage_service = StorageService::new();
let validation_service = ValidationService::new();
```

After:
```rust
let services = AppServices::new()?;
// All services available via services.cache, services.storage, etc.
```

## Testing

The concrete types make testing straightforward:

```rust
#[test]
fn test_storage() {
    let services = AppServices::new().unwrap();
    
    let data = MyData { value: 42 };
    services.storage.set("key", &data).unwrap();
    
    let loaded = services.storage.get::<MyData>("key").unwrap();
    assert_eq!(loaded, Some(data));
}
```

## Best Practices

1. **Initialize Once**: Create `AppServices` at application startup
2. **Use RefCell for Mutability**: In single-threaded contexts (WASM)
3. **Handle Errors**: All operations return `Result` types
4. **Platform-Specific Code**: Use `cfg` attributes for platform differences
5. **Async Operations**: Use appropriate runtime for platform

## Future Enhancements

- [ ] Add metrics/telemetry service
- [ ] Add authentication service
- [ ] Add networking abstraction
- [ ] Add background job service
- [ ] Add plugin system support