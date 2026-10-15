# Parallel Pipeline Execution

Seaglass supports parallel execution of pipeline nodes that don't have dependencies on each other, significantly improving performance for complex pipelines.

## Overview

When enabled, the parallel executor:
1. Analyzes the pipeline's dependency graph
2. Identifies groups of nodes that can run concurrently
3. Executes independent nodes in parallel using a thread pool
4. Maintains correct execution order for dependent nodes

## When to Use Parallel Execution

Parallel execution is beneficial when:
- Your pipeline has multiple independent branches
- You have nodes that read from the same source but process data differently
- Your system has multiple CPU cores available
- Nodes perform CPU-intensive transformations

## Enabling Parallel Execution

### CLI Usage

```bash
# Enable parallel execution
cargo run -p seaglass-cli --bin seaglass-cli -- -p pipeline.ncl --enable-parallel

# Limit the number of threads
cargo run -p seaglass-cli --bin seaglass-cli -- -p pipeline.ncl --enable-parallel --parallel-threads 4
```

### Programmatic Usage

```rust
use chrono::{TimeZone, Utc};
use seaglass::pipeline::executor::{ExecutionOptions, execute_pipeline_with_options};
use seaglass::pipeline::parallel::ParallelConfig;

let execution_timestamp = Utc
    .with_ymd_and_hms(2026, 1, 1, 0, 0, 0)
    .single()
    .expect("fixed replay timestamp is valid");
let options = ExecutionOptions {
    enable_parallel: true,
    parallel_config: Some(ParallelConfig {
        enabled: true,
        max_threads: Some(4), // Or None for automatic
        min_nodes_for_parallel: 3,
        work_stealing: true,
    }),
    execution_timestamp: Some(execution_timestamp),
    require_explicit_execution_timestamp: true,
    ..Default::default()
};

let result = execute_pipeline_with_options(&mut pipeline, input_data, options)?;
```

## Pipeline Structure for Parallelism

To maximize parallel execution benefits, structure your pipeline with independent branches:

```toml
# Two independent filters that can run in parallel
[[pipeline]]
id = "filter_high"
input_source = "file"
transformations = [
    { type_name = "Filter", column = "value", params = { condition = "value > 100" }, ... }
]

[[pipeline]]
id = "filter_low"
input_source = "file"
transformations = [
    { type_name = "Filter", column = "value", params = { condition = "value <= 100" }, ... }
]

# These can also run in parallel since they depend on different nodes
[[pipeline]]
id = "process_high"
input_source = "filter_high"
transformations = [...]

[[pipeline]]
id = "process_low"
input_source = "filter_low"
transformations = [...]
```

## Performance Analysis

The parallel executor provides analysis of your pipeline's parallelization potential:

```rust
use seaglass::pipeline::parallel::analyze_parallelism;

let analysis = analyze_parallelism(&pipeline);
analysis.print_summary();
// Output:
// Parallel Execution Analysis:
//   Total nodes: 5
//   Parallel groups: 3
//   Max parallel width: 2
//   Estimated speedup: 1.67x
```

## Limitations

1. **WASM**: Parallel execution is not available in WebAssembly builds
2. **Memory**: Each parallel thread needs its own working memory
3. **I/O Bound**: Benefits are limited for I/O-bound operations
4. **Overhead**: Small pipelines may not benefit due to threading overhead

## Interaction with Other Features

- **Streaming**: Parallel and streaming modes are mutually exclusive
- **Caching**: Each parallel node can use the cache independently
- **Memory Budget**: Memory limits apply across all parallel executions

## Debugging

Enable verbose mode to see parallel execution details:

```bash
cargo run -p seaglass-cli --bin seaglass-cli -- -p pipeline.ncl --enable-parallel -v
```

This will show:
- Which nodes are executing in parallel
- Thread pool configuration
- Execution timing for each group

## Example Pipeline

Use caller-authored pipelines with the public CLI or embedded runtime to exercise parallel execution. Standalone pipeline examples and input payloads are not distributed; the ordinary contract fixtures in crate tests remain available for focused regression checks.