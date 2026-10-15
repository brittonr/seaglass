# IndexedDB Cache for WASM

Seaglass now supports IndexedDB for high-capacity caching in web browsers, enabling efficient handling of large datasets that exceed localStorage limits.

## Overview

IndexedDB provides:
- **50MB+ storage capacity** (vs 5-10MB for localStorage)
- **Asynchronous operations** for non-blocking performance
- **Compression support** for even greater capacity
- **Automatic migration** from localStorage

## Architecture

### Storage Backends

1. **LocalStorage** (5MB)
   - Synchronous, fast for small data
   - Limited capacity
   - Default for small pipelines

2. **Compressed LocalStorage** (10MB effective)
   - Uses zstd compression
   - LRU eviction strategy
   - Good balance of speed and capacity

3. **IndexedDB** (50MB+)
   - Asynchronous operations
   - High capacity
   - Best for large datasets

### Async/Sync Bridge

Since the pipeline executor expects synchronous cache operations but IndexedDB is asynchronous, we use:
- Background worker pattern for async operations
- Channel-based communication
- Non-blocking cache misses with eventual consistency

## Configuration

### Programmatic Configuration

```rust
use seaglass::pipeline::web_cache_config::{WebCacheConfig, WebCacheBackend};

// Configure IndexedDB with 100MB capacity
let config = WebCacheConfig {
    backend: WebCacheBackend::IndexedDB,
    max_size_mb: 100,
    auto_migrate: true,
    enable_compression: true,
};

// Save configuration
config.save_to_storage()?;
```

### UI Configuration

The cache settings component allows users to:
1. Select storage backend
2. Configure capacity limits
3. Enable/disable compression
4. Trigger migration

```rust
use seaglass::components::cache_settings::CacheSettings;

rsx! {
    CacheSettings {}
}
```

## Migration

### Automatic Migration

When switching from localStorage to IndexedDB with `auto_migrate` enabled:

```rust
use seaglass::pipeline::indexed_db_cache::migration;

// Migrate existing cache data
migration::migrate_from_localstorage(100).await?;
```

### Manual Migration

```javascript
// In browser console
const migrateCache = async () => {
    const keys = Object.keys(localStorage)
        .filter(k => k.startsWith('sg_cache_'));
    
    const db = await openDB('seaglass_cache', 1);
    const tx = db.transaction('pipeline_cache', 'readwrite');
    
    for (const key of keys) {
        const value = localStorage.getItem(key);
        await tx.store.put(JSON.parse(value), key);
        localStorage.removeItem(key);
    }
    
    await tx.done;
    console.log(`Migrated ${keys.length} cache entries`);
};
```

## Performance Considerations

### Latency Comparison

| Operation | localStorage | IndexedDB |
|-----------|-------------|-----------|
| Get       | ~0.1ms      | ~1-5ms    |
| Put       | ~0.5ms      | ~2-10ms   |
| Clear     | ~0.1ms      | ~5-20ms   |

### Best Practices

1. **Use IndexedDB for**:
   - Datasets > 5MB
   - Long-running pipelines
   - Complex transformation results

2. **Use localStorage for**:
   - Quick prototyping
   - Small datasets
   - Real-time interactions

3. **Compression**:
   - Enabled by default for IndexedDB
   - ~70% reduction for typical DataFrames
   - Small CPU overhead

## Limitations

1. **Browser Support**: Modern browsers only (Chrome 24+, Firefox 16+, Safari 10+)
2. **Async Nature**: Cache misses return immediately, data loads in background
3. **Storage Quotas**: Vary by browser and available disk space
4. **Cross-Origin**: IndexedDB is origin-specific

## Testing

Use the running web application and browser developer tools to inspect IndexedDB support, cache entries, storage quotas, and migration behavior. Cache data is origin-specific; use a clean browser profile when comparing fresh and cached runs. No standalone cache demonstration page is distributed.

## Implementation Details

### Cache Key Format
```
{node_id}_{input_hash}_{config_hash}
```

### Data Structure
```rust
struct CacheEntry {
    key: String,
    data: Vec<u8>,  // Compressed DataFrame
    metadata: CacheEntryMetadata,
}

struct CacheEntryMetadata {
    size_bytes: usize,
    created_at: f64,
    last_accessed: f64,
    access_count: u32,
    compressed: bool,
}
```

### Eviction Strategy

When cache is full:
1. Sort entries by last_accessed timestamp
2. Remove least recently used entries
3. Continue until enough space is available

## Future Enhancements

1. **Shared Workers**: Use SharedWorker for cache coordination across tabs
2. **Partial Loading**: Load only required columns from cached DataFrames
3. **Background Sync**: Periodic cache optimization and cleanup
4. **Cache Warming**: Preload frequently used results
5. **Storage Persistence**: Request persistent storage permission