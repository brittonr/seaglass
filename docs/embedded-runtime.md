# Embedded Runtime Guide

Seaglass exposes a supported Rust embedding surface through the
`seaglass-runtime` crate. Host applications import this one facade rather
than directly importing CLI, web, UI, viewmodel, or document APIs. The
checkout and its transitive build dependencies are still required.

The supported embedding surface is the runtime request/result API exported at the crate root: `PipelineSpec`, `RuntimeTable`, `RuntimeColumn`, `RuntimeValue`, `ExecutionOptions`, `InMemoryRuntimeRequest`, `FileRuntimeRequest`, `RuntimePreflightResult`, `RuntimeExecutionResult`, `preflight_in_memory(...)`, `preflight_file(...)`, `preflight_prepared_file(...)`, and `RuntimeError`. The legacy `seaglass_runtime::export` module remains a compatibility adapter for web/viewmodel helper calls such as XML conversion and node reapply; it is not the host-application embedding API and may expose backend-owned types for those adapter seams.

The compatibility `export::reapply_node_transformations_at(...)` executes one node against its mutable pipeline state. If its primary input is another node's output or `ConditionalSplit` unmatched branch, a source whose most recent Run failed cannot supply its retained previous frame: reapply returns an execution error without publishing new output. A missing source and a source without the requested branch retain their separate dependency errors. Repair the source and run the pipeline again before reapplying its dependent; the native full-DAG runner resolves its own fresh per-run outputs.

`PipelineSpec.io` and the runtime `IoConfig` use the same exclusive choices: `input` is `Files`, `Provider`, or `None`, and `output` is `File`, `Provider`, or `None`. `None` supports caller-supplied in-memory tables and in-memory results. JSON/Nickel keep the flattened `input_files`/`source_endpoint` and `output_file`/`sink_endpoint` fields. A legacy empty `input_files` list alongside a provider request is accepted; nonempty file paths plus a source provider, or an output path plus a sink provider, are rejected. The shared file-format enum serializes lowercase names, accepts `xls`/`xlsx` as Excel on import, and rejects unknown formats at deserialization.

Node IDs are validated, nonblank `NodeId` values in durable `NodeSpec` and runtime `Node`; construct them with `NodeId::try_from(...)` or deserialize them, then pass the validated ID to `NodeSpec::new` or `Node::new`. `InputSource::{Node, NodeUnmatched}` also take `NodeId`; parsing an untrusted legacy scalar with `InputSource::from_string(...)` now returns `Result`. Tagged node references retain literal IDs such as `original`, `file`, and `step:unmatched`; only untagged legacy scalars interpret `original`/`file` as built-ins and the trailing `:unmatched` as a source kind. Editor graphs still store their separate String identifiers and validate them before accepting or loading a graph.

`ProviderEndpointSpec::new` and deserialization reject blank provider or endpoint names and inline credential material before a request can enter durable configuration. Credential-bearing `*_ref` parameters such as `dsn_ref` and `password_ref` must contain a non-empty host-owned `cred://...` reference. A validated request does **not** authorize host access: provider execution still requires a separately supplied host capability, which resolves and authorizes the reference. Rejection errors do not echo the credential.

Rust callers import durable endpoint contracts from `seaglass_kernel::pipeline`: `ProviderEndpointSpec::new(ProviderEndpointRequest { provider, endpoint, params })`, `set_param(ProviderParameter { key, value })`, and `param_contains_inline_credentials(ProviderParameterRef { key, value })`. Host traits, policy, capability, and errors belong to `seaglass_registry_model`, not executor or runtime re-exports. Pass the caller-owned `ProviderHostCapability` through `ExecutionOptions::provider_host`.

Every `ProviderEndpointHost` must implement `validate_source_invocation(...)` explicitly and enforce its host-owned source path/format restrictions without dispatch or filesystem effects. Host wrappers must preserve the wrapped host's admission checks; there is no permissive default implementation.

Invalid durable versions are rejected when a spec enters the runtime wrapper; invalid `io.input_format` and `io.output_format` values are rejected at the serialized wire boundary. File-format and endpoint deserialization errors avoid echoing untrusted values, including credential-like strings.

Endpoint parameter names and URL/connection-string options such as `X-API-Key`, `api.key`, ODBC `PWD`, and `Cookie` count as inline authority. Recognizable `Bearer`/`Basic` and `Cookie`/`Set-Cookie` headers and credential assignments remain forbidden even when hidden in a neutral parameter such as `tag`. Strict Nickel pipeline and mapping text/file evaluators omit source excerpts containing those patterns; pipeline graph-validation messages containing them are omitted too. Benign diagnostics remain visible. Use a host-resolved `cred://...` value in a credential-bearing `_ref` parameter (for example `cookie_ref=cred://warehouse/source`) instead.

The endpoint credential boundary scans every recognizable URI authority, including URLs embedded in other URL query values (for example `url=https://alice:violet-anvil@other.example/data`) and a single percent-encoded nested URL. This applies to endpoint strings and neutral parameters alike. Ordinary nested URLs, `email=alice@example.com` query values, and non-empty host-owned `cred://...` references remain valid.

Config-Nickel generic contract, theme/keybindings, and strict pipeline/mapping file diagnostics replace source paths containing recognizable inline credential syntax with `authored source path omitted`; ordinary file paths remain visible. Config-Nickel generic evaluation/contract errors containing recognizable credential syntax omit the source excerpt and location instead of echoing it.

Authored diagnostic redaction retains a controlled missing-import cause from the diagnostic header, allowing shells to recommend `--lib-path` / `SEAGLASS_LIB_PATH` without returning import paths, source excerpts, or credential values. Matching words inside quoted source do not classify another error as an import failure. Repeated contract/pipeline redaction preserves the first redacted message and its safe cause.

Typed Nickel projections, including generic text/file contracts and strict pipeline/mapping evaluators, return a fixed `Deserialization` error when a caller's Rust target type does not match an evaluated value. Serde's type errors can quote arbitrary authored values, so those details are not returned; successful projections and benign contract or graph diagnostics are unchanged.

For the shared shell/core taxonomy across runtime, SQL, web, CLI, cache, and pipeline
execution surfaces, see [Deterministic execution boundary](deterministic-execution-boundary.md).

## Replay timestamp API map

Choose the timestamp surface by caller intent:

| Caller intent | Runtime/API surface | Timestamp contract |
| --- | --- | --- |
| Byte-identical replay, audit receipts, or cache evidence | `execute_in_memory(...)`, `execute_file(...)`, or direct `execute_pipeline_with_options(...)` with caller-built options | Set `execution_timestamp: Some(fixed_utc)` and `require_explicit_execution_timestamp: true`. Replay/audit mode fails closed if the timestamp is missing. |
| Normal embedded convenience with no replay claim | Runtime calls with `ExecutionOptions::default()` | Compatibility behavior may use shell-captured/ambient execution time. Do not use this path as audit evidence. |
| CLI/headless operator replay | `seaglass-cli` or `seaglass-run` with `--audit-receipt` | Pass `--execution-timestamp <RFC3339>`; the shell converts it into the same explicit runtime options. |

For replayable library calls, set both fields together:

```rust
let options = ExecutionOptions {
    execution_timestamp: Some(execution_timestamp),
    require_explicit_execution_timestamp: true,
    ..Default::default()
};
```

An explicit timestamp is necessary but not sufficient to replay changing files
or external sources: retain the receipt's input and planner facts and replay
with the same pipeline, data, options, and environment. When the host owns
those facts, `DeterministicExecutionRequest::new(timestamp, facts, options)`
validates them and yields `ExecutionOptions` through `.into_options()`.

## Preflight / Dry-Run

Use preflight when you need side-effect-free planning and validation. Preflight loads and validates the pipeline, builds the redaction-safe decision report, and returns the chosen plan without executing nodes, writing sinks, or mutating cache state.

| Facade | When to use | Notes |
| --- | --- | --- |
| `preflight_in_memory(...)` | You already have a `PipelineSpec` and in-memory input metadata. | The caller still supplies the request shape, but no rows are produced and no sinks are written. |
| `preflight_file(...)` | You want to inspect a pipeline file through the public runtime facade. | File loading, request policy checks, and planning happen without a sink write; some plans reject unsafe native sink paths during preflight, and execution always enforces sink admission before writing. |
| `preflight_prepared_file(...)` | You already prepared a file request and only need planning. | Reuses the prepared request without executing nodes or mutating cache state. |

Preflight is a planning/safety check, not a guarantee that later execution will succeed on real data. If you need byte-identical replay evidence or sink output, use `execute_*` with explicit timestamps instead.

File preflight cannot promise a later sink write: native output policy accepts
only relative paths contained under the current directory (no `..`, symlink
escape, or implicit overwrite). `RuntimeFilePolicy` does not currently grant
trusted absolute output paths, even for host-supplied overrides. Some plans
reject an absolute override during preflight; others can pass planning but
reject it during execution. Both paths return a structured `RuntimeError`,
without writing the sink. Use a relative path under a writable current
directory and set `allow_output_overwrite` explicitly if replacement is
intended. Absolute input paths are permitted subject to input file policy.

`OutputPathRejected` diagnostics omit the rejected `path` field while retaining
the policy reason; the typed executor error still carries the path for
in-process handling. Absolute/rooted path denials suggest using a relative
path under the allowed output root. Failure receipts retain these public
reasons, and their normal redaction gate still withholds reasons containing
private paths, URLs, or credentials.

## Use from a separate Rust application

The currently supported distribution is a **local Seaglass source checkout**.
This is not a crates.io package or a tested remote Git dependency. For example,
in a host application's `Cargo.toml` (`/opt/seaglass` stands for the path to
your own Seaglass checkout):

```toml
[package]
name = "my-seaglass-host"
version = "0.1.0"
edition = "2021"

[dependencies]
seaglass-runtime = { path = "/opt/seaglass/seaglass-runtime" }
chrono = "0.4"

# Cargo applies patches from the *host* manifest, not from the dependency's
# workspace. Match the checked-out Seaglass workspace's Polars patches.
[patch.crates-io]
polars-async = { path = "/opt/seaglass/patches/polars-async" }
polars-plan = { path = "/opt/seaglass/patches/polars-plan" }
polars-io = { path = "/opt/seaglass/patches/polars-io" }
polars-core = { path = "/opt/seaglass/patches/polars-core" }
polars-utils = { path = "/opt/seaglass/patches/polars-utils" }
polars-expr = { path = "/opt/seaglass/patches/polars-expr" }
polars-lazy = { path = "/opt/seaglass/patches/polars-lazy" }
polars-mem-engine = { path = "/opt/seaglass/patches/polars-mem-engine" }
```

Keep the checkout available at this path for Cargo's transitive workspace
path dependencies. Cargo also needs access to the checkout's pinned Git
dependencies (including private sources); a path dependency does not bundle
those sources. The root-owned patch section is required when the host builds
independently, since Cargo ignores patch sections in dependencies. Do not
copy this manifest as a promise of crates.io publication or of a self-contained
vendored SDK. The examples below use only the runtime facade plus the
explicit `chrono` dependency for constructing a replay timestamp.

### In-Memory Execution

Save the following as `src/main.rs` in the separate host project above.

Node IDs are validated; the example converts the literal ID fallibly and
propagates an error if it is invalid.

```rust
use chrono::{TimeZone, Utc};
use seaglass_runtime::{
    ExecutionOptions, InMemoryRuntimeRequest, InputSource, NodeSpec, OutputMode,
    PipelineSpec, RuntimeColumn, RuntimeError, RuntimeTable, TransformationSpec,
    execute_in_memory, preflight_in_memory,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input = RuntimeTable::new(vec![RuntimeColumn::text("name", ["alice", "bob"])?])?;
    let execution_timestamp = Utc
        .with_ymd_and_hms(2026, 1, 1, 0, 0, 0)
        .single()
        .expect("fixed replay timestamp is valid");

    let mut spec = PipelineSpec::new("2026-01-01T00:00:00Z".to_string());
    spec.pipeline.push(NodeSpec {
        id: "upper".try_into()?,
        name: "Uppercase".to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: vec![TransformationSpec {
            type_name: "UpperCase".to_string(),
            column: "name".to_string(),
            description: String::new(),
            enabled: true,
            params: None,
            where_clause: None,
            validate: None,
            output_mode: OutputMode::Replace,
            order: 0,
        }],
    });

    let request = InMemoryRuntimeRequest {
        pipeline: spec,
        input,
        options: ExecutionOptions {
            execution_timestamp: Some(execution_timestamp),
            require_explicit_execution_timestamp: true,
            ..Default::default()
        },
    };
    let plan = preflight_in_memory(request.clone())?;
    println!("preflight_backend={}", plan.metadata.backend);
    let result = match execute_in_memory(request) {
        Ok(result) => result,
        Err(RuntimeError::ExecutionFailedWithReceipt { reason, receipt, .. }) => {
            eprintln!("phase={} reason={reason}", receipt.failed_phase);
            return Err(reason.into());
        }
        Err(error) => return Err(error.into()),
    };
    assert_eq!(result.output.column_display_values("name")?, ["ALICE", "BOB"]);
    println!("run_id={}", result.receipt.run_id);
    Ok(())
}
```

Run `cargo run` from the host project directory after substituting your
checkout path in its manifest. This executes the real runtime, checks
`ALICE`/`BOB`, and prints the returned receipt's run ID.

### File-Driven Execution

Load and execute a pipeline file (`.ncl` is the authored format):

```rust
use chrono::{TimeZone, Utc};
use seaglass_runtime::{
    execute_file, ExecutionOptions, FileRuntimeRequest, RuntimeFilePolicy,
};
use std::path::PathBuf;

let execution_timestamp = Utc
    .with_ymd_and_hms(2026, 1, 1, 0, 0, 0)
    .single()
    .expect("fixed replay timestamp is valid");

let result = execute_file(FileRuntimeRequest {
    pipeline_path: PathBuf::from("pipeline.ncl"),
    import_paths: Vec::new(),
    input_path_override: Some(PathBuf::from("data/input.csv")),
    output_path_override: Some(PathBuf::from("output.csv")),
    options: ExecutionOptions {
        execution_timestamp: Some(execution_timestamp),
        require_explicit_execution_timestamp: true,
        ..Default::default()
    },
    file_policy: RuntimeFilePolicy::default(),
})?;

println!("nodes_executed={}", result.metadata.nodes_executed);
```

To inspect the plan before committing an output, retain the request:
`preflight_file(request.clone())?` does not create the sink, while
`execute_file(request)?` enforces the native output-path policy and writes it.

## Pipeline File Formats

| Format | Extension | Role |
|--------|-----------|------|
| Nickel | `.ncl` | **Authored format** — write pipelines here |
| JSON | `.json` | Compatibility/interchange format |
| Seaglass Binary | `.sg` | Compatibility/interchange format (Automerge) |

All three formats are loadable through `execute_file` and `seaglass-run`.

## Result Types

`RuntimeExecutionResult` includes:
- `output: RuntimeTable` — backend-neutral columnar data
- `metadata: RuntimeExecutionMetadata` — backend, nodes executed, timing, plan outcome
- `validation: RuntimeValidationSummary` — error and warning counts
- `pipeline: PipelineSpec` — the durable spec after overrides
- `receipt` — run ID, semantic timestamp, pipeline/options/output digests, and
  replay-relevant facts on successful execution
- `validation_report` — detailed validation findings

Output tables are backed by the engine frame and converted to `RuntimeValue`s
lazily. `row_count()`, `column_count()`, `column_names()`, and
`column_data_types()` read frame metadata without converting values; the first
`columns()` or `column(...)` call converts every value once (clones share that
conversion). Use `output.head(n)` to preview leading rows without converting the
rest of the table.

## Arrow Interchange

For host applications that work with Arrow-shaped data, use the adapter module:

```rust
use seaglass_runtime::adapters::arrow::RuntimeArrowTable;

let arrow_batch = result.output.to_arrow_interchange();
let column_names = arrow_batch.column_names();
let table = arrow_batch.into_table();
```

## Polars Compatibility Adapter

Host applications that only need the supported embedding surface should stay on the crate-root `RuntimeTable` request/result API. Callers that intentionally need concrete Polars helpers should import them from `seaglass_runtime::adapters::polars`, which is the explicit backend-owned adapter boundary. The legacy `seaglass_runtime::export` functions remain compatibility wrappers that delegate to that adapter path for web/viewmodel migration.

`runtime_table_to_data_frame` returns the engine frame unchanged for tables
produced by the engine or by `data_frame_to_runtime_table`, so `Date`,
`Datetime`, `Decimal`, `List`, and narrow integer dtypes round-trip losslessly.
Tables built from `RuntimeColumn`s convert value by value to `String`,
`Boolean`, `Int64`, or `Float64` columns.

## Error Handling

Runtime execution entrypoints return `Result<T, RuntimeError>`. Runtime table
construction returns `RuntimeTableError` before a request can be submitted.
The stable runtime error variants include:

- `InvalidRequest` — invalid SDK option combinations such as enabled cache
  without a cache configuration
- `PipelineRead` — file not found or I/O failure
- `PipelineLoad` — parse/evaluation failure
- `PipelineValidation` — structural validation failure
- `PipelineValidationWithReceipt` — post-load validation or file-policy failure with a replayable failure receipt
- `UnsupportedPipelineFormat` — unsupported file extension
- `MissingInputFile` / `MissingOutputFile` — file policy required a path that the durable spec or override did not provide
- `SteelUnsupportedPolicy` / `SteelExecution` — Steel scripted-transform policy or execution boundary failure
- `ExecutionFailed` / `ExecutionFailedWithReceipt` — backend execution failure, including replay/audit requests missing an explicit timestamp

Errors never leak backend-internal types (no `PolarsError`, `DataFrame`, etc.).

## Compile-Checked Examples

The crate ships with in-memory and file-driven examples aligned with the
uppercase fixture (`alice`, `bob` → `ALICE`, `BOB`). Both supply the replay
timestamp and fail-closed flag:

```bash
cargo run -p seaglass-runtime --example in_memory
cargo run -p seaglass-runtime --example run_file
```

Expected stable fields include `backend=polars`, `nodes_executed=1`, and
`rows=2`. `run_file` also preflights the request and prints its persisted CSV
and receipt run ID. It generates a default JSON pipeline from a durable
`PipelineSpec` and writes input CSV into a temporary directory under the
working directory; it does not modify repository fixtures, but needs the
working directory to be writable because native output paths are relative.
To run your own pipeline, pass all three file paths:

```bash
cargo run -p seaglass-runtime --example run_file -- pipeline.ncl input.csv output.csv
```

The separate host can use the same `FileRuntimeRequest` from the file-driven
section above. `preflight_file(request.clone())` checks planning without
writing an output; then `execute_file(request)` writes the specified sink.

## Hello-Pipeline Fixture

`seaglass-runtime/tests/hello_pipeline.rs` is the smallest product-facing fixture for the runtime API. It proves that a host can execute a durable `PipelineSpec` plus backend-neutral `RuntimeTable` without CLI, web, UI, viewmodel, document, or Polars public types. It also includes a negative replay/audit request that sets `require_explicit_execution_timestamp = true` without a timestamp and verifies that the runtime fails closed with a structured error.
