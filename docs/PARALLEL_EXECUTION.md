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
seaglass-cli -p pipeline.ncl --enable-parallel

# Limit the number of threads
seaglass-cli -p pipeline.ncl --enable-parallel --parallel-threads 4
```

`--enable-parallel` and `--parallel-threads` are `seaglass-cli` controls; `seaglass-run` does not accept them. `--enable-parallel` always selects the parallel scheduler (groups smaller than three nodes still run one node at a time). `--parallel-threads 4` on its own selects it only when some group of three or more nodes can run together, and otherwise the plan stays sequential; the log's `Execution plan:` line shows which scheduler was chosen.

### Programmatic Usage

```rust
use chrono::{TimeZone, Utc};
use seaglass_pipeline::executor::{ExecutionOptions, execute_pipeline_with_options};
use seaglass_pipeline::parallel::ParallelConfig;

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

### Thread and group limits

- `max_threads` (CLI `--parallel-threads`) sizes a dedicated node-execution thread pool. The pool is built once and reused across groups and runs; it is rebuilt only when a different thread count is requested. The size is capped by the number of nodes in the group, because more workers than nodes cannot run more work: a huge value such as `--parallel-threads 4294967295` runs with one worker per node instead of asking the OS for that many threads. `None` uses rayon's global pool.
- `min_nodes_for_parallel` is the smallest DAG group that runs concurrently. Smaller groups run sequentially. When `enable_parallel` is false, an enabled `ParallelConfig` selects the parallel scheduler only if at least one group reaches this size.

## Pipeline Structure for Parallelism

To maximize parallel execution benefits, structure your pipeline with independent branches. A group of nodes runs concurrently only when it has at least `min_nodes_for_parallel` nodes. The CLI uses the default of 3 and has no flag to change it, so a group of two runs one node after the other. This pipeline has two layers of three nodes:

```nickel
let T = import "transforms.ncl" in
{
  version = "0.1.0",
  io = {
    input_files = ["in.csv"],
    output_file = "out.csv",
  },
  pipeline = [
    # Three independent filters read the same input: one group of three nodes
    { id = "filter_high", name = "High", input_source = "original", transformations = [T.filter "value > 150"] },
    { id = "filter_mid", name = "Mid", input_source = "original", transformations = [T.filter "value > 50 AND value <= 150"] },
    { id = "filter_low", name = "Low", input_source = "original", transformations = [T.filter "value <= 50"] },
    # Each processing node depends on a different filter, so these three can run together too
    { id = "process_high", name = "Process high", input_source = "filter_high", transformations = [T.add "value" 1] },
    { id = "process_mid", name = "Process mid", input_source = "filter_mid", transformations = [T.add "value" 2] },
    { id = "process_low", name = "Process low", input_source = "filter_low", transformations = [T.add "value" 3] },
  ],
}
```

The output file receives the last node's result (`process_low` here). A branch
nothing reads, with no `Export` and no enabled rule, is **not executed** — its
transformations never run, so even a transformation that would fail there is
skipped — and `seaglass-cli` warns `no node reads 'process_high', 'process_mid' and
they have no Export, so their rows are discarded ...`. A branch that ends in an
`Export` or carries an enabled rule is executed (the side file is written, the rule
is enforced, and a failing transformation there stops the run) and is not reported
as discarded.

## Performance Analysis

The parallel executor provides analysis of your pipeline's parallelization potential:

```rust
use seaglass_pipeline::parallel::analyze_parallelism;

let analysis = analyze_parallelism(&pipeline);
println!("{}", analysis.summary());
// Output:
// Parallel Execution Analysis:
//   Total nodes: 5
//   Parallel groups: 3
//   Max parallel width: 2
//   Estimated speedup: 1.67x
```

`Parallel groups` counts dependency layers, and `Estimated speedup` is an Amdahl's-law estimate computed from this machine's CPU core count, so the figures above are only an example.

## Limitations

1. **WASM**: Parallel execution is not available in WebAssembly builds
2. **Memory**: Each parallel thread needs its own working memory
3. **I/O Bound**: Benefits are limited for I/O-bound operations
4. **Overhead**: Small pipelines may not benefit due to threading overhead

## Interaction with Other Features

- **Streaming**: A streaming request runs sequentially. With both `--enable-streaming` and `--enable-parallel` the plan is downgraded to the sequential scheduler, and the log says `Execution plan downgraded to scheduler=Sequential, sink=StreamingFile: streaming requests run with sequential scheduling`
- **Caching**: Each parallel node can use the cache independently
- **Memory Budget**: Memory limits apply across all parallel executions

## Debugging

The run's default log (no `-v` needed) names the scheduler and thread count:

```bash
seaglass-cli -p pipeline.ncl --enable-parallel --parallel-threads 4
# Execution plan: scheduler=Parallel { max_threads: Some(4), min_group_nodes: 3 }, sink=NativeFile, materialization=Checkpoint
```

`--parallel-threads` sizes the pool of a run that also passes `--enable-parallel`. Without that flag `seaglass-cli` warns `--parallel-threads alone selects the parallel scheduler only when a group of three or more nodes runs together; pass --enable-parallel to always select it`, because the value still sizes the pool of a run whose group structure selects the parallel scheduler.

The log does not list which nodes ran concurrently or time each group; `analyze_parallelism` reports the group structure of a pipeline before a run. [debug_mode.md](debug_mode.md) covers the logging controls (`-v`, `RUST_LOG`, `--log-file`).