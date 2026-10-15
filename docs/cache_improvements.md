# Seaglass Cache Improvements Analysis

## Current Cache Implementations

### 1. **Pipeline Cache** (`src/pipeline/cache.rs`)
- **Type**: Disk-based Parquet cache for native, localStorage for WASM
- **Eviction**: Simple LRU based on timestamp
- **Limitations**:
  - Fixed TTL (24 hours)
  - Simple size-based eviction without considering importance
  - No cache warming
  - No adaptive sizing

### 2. **Compressed Web Cache** (`src/pipeline/compressed_web_cache.rs`)
- **Type**: WASM-specific with compression
- **Eviction**: LRU based on access time
- **Limitations**:
  - Simple compression (whitespace removal)
  - Fixed max entries (50)
  - No priority-based eviction

### 3. **Memory Budget** (`src/pipeline/memory_budget.rs`)
- **Type**: In-memory DataFrame cache with priority
- **Eviction**: Priority-based (Low, Normal, High, Critical)
- **Strengths**: Good priority system
- **Limitations**:
  - No frequency tracking
  - No adaptive budget adjustment

### 4. **DataFrame Display Cache** (`src/services/dataframe_display_cache.rs`)
- **Type**: Page and cell-level caching
- **Eviction**: LRU with access count consideration
- **Limitations**:
  - Fixed cache sizes
  - No intelligent pre-fetching

### 5. **Expression Cache** (`seaglass-expressions/src/optimizer/expression_cache.rs`)
- **Type**: AST and Polars expression cache
- **Eviction**: Simple LRU
- **Limitations**:
  - No cost-based eviction

### 6. **DataFrame Cache** (`src/pipeline/executor/dataframe_cache.rs`)
- **Type**: In-memory with TTL
- **Eviction**: Time-based + oldest entry
- **Limitations**:
  - Fixed TTL
  - No access pattern learning

## Proposed Improvements

### 1. **Adaptive Cache Sizing**
- Monitor memory pressure and adjust cache sizes dynamically
- Implement elastic caching that grows/shrinks based on available memory

### 2. **Smart Eviction Policies**

#### A. **Multi-Factor Scoring**
Combine multiple factors for eviction decisions:
- Frequency (how often accessed)
- Recency (when last accessed)
- Cost (how expensive to recompute)
- Size (memory footprint)
- Priority (user-defined importance)

#### B. **LRFU (Least Recently/Frequently Used)**
Combines recency and frequency with a weighted formula

#### C. **Cost-Aware Eviction**
Track computation time and prefer evicting cheap-to-recompute items

### 3. **Cache Warming Strategies**

#### A. **Predictive Prefetching**
- Track access patterns to predict next likely accesses
- Pre-compute transformations during idle time

#### B. **Pipeline Analysis**
- Analyze DAG to identify critical paths
- Pre-cache nodes on critical paths

### 4. **Tiered Caching**
- Hot tier: In-memory for frequent access
- Warm tier: Compressed in-memory
- Cold tier: Disk/localStorage

### 5. **Cache Statistics & Monitoring**
- Hit rate by cache type
- Memory efficiency metrics
- Cost savings (time saved by cache hits)
- Eviction effectiveness

### 6. **Intelligent Key Generation**
- Content-aware hashing that considers semantic equivalence
- Normalization of transformations before hashing

### 7. **Cache Coordination**
- Unified cache manager to coordinate between different caches
- Prevent duplicate caching across layers
- Smart promotion/demotion between cache tiers