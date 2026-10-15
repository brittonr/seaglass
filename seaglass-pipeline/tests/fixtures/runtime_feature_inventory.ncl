# Source-derived runtime feature inventory for the runtime coverage matrix.
#
# Each family records the values the matrix must classify and the source files
# used by the checker to refresh or validate that family before row comparison.

let NonEmptyString = std.contract.from_predicate (fun value =>
  std.is_string value && std.string.length value > 0
) in

let Source = {
  path | NonEmptyString,
  purpose | NonEmptyString,
  symbols | Array NonEmptyString,
} in

let InventoryFamily = {
  values | Array NonEmptyString,
  sources | Array Source,
} in

let FeatureInventory = {
  metadata | {
    schema_version | NonEmptyString,
    purpose | NonEmptyString,
  },
  entrypoints | InventoryFamily,
  input_sources | InventoryFamily,
  execution_policies | InventoryFamily,
  output_modes | InventoryFamily,
  validation_modes | InventoryFamily,
  runtime_table_values | InventoryFamily,
  runtime_state_axes | InventoryFamily,
  pipeline_spec_formats | InventoryFamily,
  data_io_formats | InventoryFamily,
  transformation_families | InventoryFamily,
  failure_families | InventoryFamily,
} in

let source = fun src_path source_purpose source_symbols => {
  path = src_path,
  purpose = source_purpose,
  symbols = source_symbols,
} in

{
  metadata = {
    schema_version = "1",
    purpose = "Runtime feature inventory used to detect drift before matrix row validation.",
  },

  entrypoints = {
    values = [
      "seaglass-pipeline::runtime::execute_in_memory",
      "seaglass-pipeline::runtime::execute_file",
      "seaglass-pipeline::runtime::preflight_in_memory",
      "seaglass-pipeline::runtime::preflight_file",
      "seaglass-pipeline::runtime::prepare_file_runtime_request+execute_prepared_file",
      "seaglass-pipeline::runtime::preflight_prepared_file",
      "seaglass-runtime::in_memory_facade",
      "seaglass-runtime::file_facade",
      "seaglass-runtime::preflight_in_memory",
      "seaglass-runtime::preflight_file",
      "seaglass-runtime::preflight_prepared_file",
      "seaglass-run",
      "seaglass-cli compatibility path",
      "seaglass-cli schema-discovery operator index",
    ],
    sources = [
      source "seaglass-pipeline/src/runtime/mod.rs" "Pipeline runtime requests, preparation, preflight, and execution entrypoints." ["execute_in_memory", "execute_file", "preflight_in_memory", "preflight_file", "prepare_file_runtime_request", "execute_prepared_file", "preflight_prepared_file"],
      source "seaglass-runtime/src/lib.rs" "Product runtime facade exports." ["execute_in_memory", "execute_file", "preflight_in_memory", "preflight_file", "execute_prepared_file", "preflight_prepared_file", "prepare_file_runtime_request"],
      source "seaglass-runtime/src/execution.rs" "Public runtime facade preflight exports." ["preflight_in_memory", "preflight_file", "preflight_prepared_file"],
      source "seaglass-runtime/src/adapters.rs" "Facade request/observation adapters." ["RuntimeObservation adapter surface"],
      source "seaglass-runtime/src/export.rs" "Facade output/export helpers." ["Runtime export helpers"],
      source "seaglass-cli/src/runner.rs" "`seaglass-run` process entrypoint behavior." ["run"],
      source "seaglass-cli/src/main.rs" "CLI command dispatch and compatibility binary wiring." ["main"],
      source "seaglass-cli/src/cli/commands/schema/discovery.rs" "Metadata-only schema/type discovery operator index command." ["run", "Query"],
      source "seaglass-cli/src/cli/options.rs" "Runtime CLI option surface." ["Cli"],
      source "seaglass-cli/src/cli/pipeline/execution.rs" "CLI compatibility execution path and error mapping." ["execute_raw", "map_runtime_error"],
    ],
  },

  input_sources = {
    values = ["Original", "File", "Node(id)", "NodeUnmatched(id)"],
    sources = [
      source "seaglass-kernel/src/pipeline/mod.rs" "Canonical InputSource enum variants." ["InputSource"],
      source "seaglass-types/src/pipeline/input/source.rs" "Compatibility helpers and serde/string behavior for InputSource." ["InputSource", "from_string", "get_node_id", "is_unmatched"],
    ],
  },

  execution_policies = {
    values = [
      "standard sequential",
      "parallel-ready groups",
      "supported streaming",
      "unsupported streaming reject/downgrade",
      "fully lazy",
      "eager/materialized",
      "planner-inserted barrier",
      "steel scripted transformations rejected by default",
      "steel built-in evaluator opt-in",
    ],
    sources = [
      source "seaglass-pipeline/src/executor/mod.rs" "ExecutionOptions and top-level execution policy wiring." ["ExecutionOptions", "execute_pipeline_with_options"],
      source "seaglass-pipeline/src/executor/mod.rs" "Request-scoped runtime extension policy for default Steel rejection and explicit built-in evaluator opt-in." ["RuntimeExtensionPolicy", "SteelRuntimePolicy", "allow_steel_scripted_transformations", "fingerprint"],
      source "seaglass-pipeline/src/executor/planner.rs" "Execution plan facts, policy decisions, and barriers." ["build_execution_plan", "ExecutionFacts"],
      source "seaglass-pipeline/src/executor/materialization.rs" "Materialization policy derivation." ["MaterializationPolicy"],
      source "seaglass-pipeline/src/executor/cache_strategy.rs" "Cache-driven eager/materialization behavior." ["CacheStrategy"],
    ],
  },

  output_modes = {
    values = ["replace output", "new column output", "append/retain where supported", "export/sink output"],
    sources = [
      source "seaglass-types/src/pipeline/node.rs" "Node output mode model and transformation application metadata." ["OutputMode"],
      source "seaglass-pipeline/src/executor/runtime_state.rs" "Runtime retained-output state." ["RuntimeState"],
      source "seaglass-pipeline/src/executor/orchestrator.rs" "Resolved output retention and sink post-processing behavior." ["PipelineOrchestrator"],
      source "seaglass-pipeline/src/runtime/mod.rs" "Runtime output table/result shape." ["InMemoryRuntimeResult", "FileRuntimeResult"],
    ],
  },

  validation_modes = {
    values = ["warn", "fail/abort", "inactive/disabled", "validation-only node execution"],
    sources = [
      source "seaglass-pipeline/src/executor/validation.rs" "Executor validation application and fail/warn behavior." ["apply_node_validation"],
      source "seaglass-pipeline/src/validation/report.rs" "Validation report retention model." ["ValidationReport"],
      source "seaglass-types/src/pipeline/node.rs" "Node validation rule fields." ["Node validations"],
    ],
  },

  runtime_table_values = {
    values = ["Null", "Boolean", "Integer", "Float", "Text"],
    sources = [
      source "seaglass-pipeline/src/runtime/table.rs" "Runtime table/value exchange model." ["RuntimeTable", "RuntimeValue"],
    ],
  },

  runtime_state_axes = {
    values = [
      "no cache",
      "cache miss then write",
      "cache hit replay",
      "cache-ineligible node",
      "budget within limit",
      "budget exceeded",
      "retained primary output",
      "retained unmatched output",
      "validation report retention",
      "content-addressed identity",
      "typed artifact provenance",
      "executable transcript replay",
      "refactor unresolved-reference diagnostics",
      "shell-owned capability audit",
      "remote dependency sync preconditions",
      "schema/type discovery catalog",
      "schema/type discovery operator index",
      "steel cache/provenance identity",
    ],
    sources = [
      source "seaglass-pipeline/src/cache/mod.rs" "Cache interface and cache replay semantics." ["UnifiedCache"],
      source "seaglass-pipeline/src/executor/cache_strategy.rs" "Cache skip/replay strategy." ["CacheStrategy"],
      source "seaglass-pipeline/src/executor/runtime_state.rs" "Retained outputs and node runtime state." ["RuntimeState"],
      source "seaglass-pipeline/src/executor/orchestrator.rs" "Cache, budget, and retained-output orchestration." ["PipelineOrchestrator"],
      source "seaglass-pipeline/src/memory.rs" "Memory budget and tracking model." ["MemoryTracker", "MemoryBudget"],
      source "seaglass-pipeline/src/validation/report.rs" "Validation report retention model." ["ValidationReport"],
      source "seaglass-types/src/pipeline/fingerprint.rs" "Content-addressed pipeline behavior identity records." ["PipelineFingerprint", "PipelineBehaviorIdentity"],
      source "seaglass-pipeline/src/artifact_provenance.rs" "Typed artifact provenance and replay validation." ["TypedArtifactProvenance", "validate_replay"],
      source "seaglass-script-tools/src/transcript/runner.rs" "Executable transcript fixture replay model." ["run_fixture", "Run"],
      source "seaglass-types/src/pipeline/refactor/session.rs" "Structured graph refactor diagnostics and execution disposition records." ["RefactorSessionRecord", "RefactorDiagnostic"],
      source "seaglass-types/src/pipeline/execution/capabilities.rs" "Shell-owned execution capability inventory." ["ExecutionCapabilitySurface", "execution_capability_inventory", "audit_execution_capabilities"],
      source "seaglass-types/src/pipeline/remote/dependency/sync.rs" "Future-only hash-addressed remote dependency preconditions." ["RemoteDependencySyncPreconditions", "validate"],
      source "seaglass-types/src/pipeline/schema/type/discovery.rs" "Pure schema/type discovery catalog and search helpers." ["SchemaTypeDiscoveryCatalog", "validate"],
      source "seaglass-cli/src/cli/commands/schema/discovery.rs" "CLI operator index over schema/type discovery catalogs." ["run", "query_catalog"],
      source "seaglass-pipeline/src/runtime/steel_mapping.rs" "Steel runtime transformation identity, cache/provenance fingerprints, and backend-neutral result materialization." ["RuntimeSteelTransformationIdentity", "RuntimeSteelDeclaredSchemaIdentity", "evaluate_enabled_steel_transformations", "materialize_last_enabled_steel_result"],
    ],
  },

  pipeline_spec_formats = {
    values = [".ncl authored Nickel", ".json compatibility", ".sg compatibility", "unsupported pipeline extension rejection"],
    sources = [
      source "seaglass-pipeline/src/runtime/mod.rs" "Runtime pipeline-spec loading and unsupported-extension rejection." ["FileRuntimeRequest", "prepare_file_runtime_request"],
      source "seaglass-types/src/parsed/mod.rs" "Parsed durable pipeline format exports." ["ParsedFileFormat"],
    ],
  },

  data_io_formats = {
    values = ["csv", "json", "parquet", "xml", "excel/xlsx/xls", "unsupported data-output format rejection"],
    sources = [
      source "seaglass-pipeline/src/runtime/mod.rs" "Runtime file input/output extension policy." ["execute_file"],
      source "seaglass-fileio/src/lib.rs" "Workspace file I/O format support imported by runtime paths." ["FileFormat"],
      source "seaglass-cli/src/runner.rs" "Runner output format behavior and unsupported extension handling." ["seaglass-run output"],
    ],
  },

  transformation_families = {
    values = [
      "column rename/remove/reorder",
      "row filter/sort/deduplicate/sample",
      "string/case operations",
      "type casts",
      "computed columns and SQL expressions",
      "aggregate/group-by",
      "join",
      "conditional split",
      "export",
      "validation-only execution",
      "steel lisp scripted transformations",
    ],
    sources = [
      source "seaglass-types/src/parsed/transform/type.rs" "Canonical TransformationType variants." ["TransformationType"],
      source "seaglass-transformations/src/init.rs" "Built-in registry initialization." ["register_all_builtin"],
      source "seaglass-transformations/src/implementations/string_ops/mod.rs" "String/case transformation registration." ["register_string_transformations"],
      source "seaglass-transformations/src/implementations/numeric_ops/mod.rs" "Numeric transformation registration." ["register_numeric_transformations"],
      source "seaglass-transformations/src/implementations/datetime_ops/mod.rs" "Datetime/type-related registration." ["register_datetime_transformations"],
      source "seaglass-transformations/src/implementations/regex_ops.rs" "Regex transformation registration." ["register_regex_transformations"],
      source "seaglass-transformations/src/implementations/type_ops.rs" "Type cast transformation registration." ["register_type_transformations"],
      source "seaglass-transformations/src/implementations/data_ops/mod.rs" "Data/row/aggregate/export transformation registration." ["register_data_transformations"],
      source "seaglass-transformations/src/implementations/conditional_ops.rs" "Conditional transformation registration." ["register_conditional_transformations"],
      source "seaglass-transformations/src/wasm_registry.rs" "WASM registry parity for transformation families." ["WasmTransformationRegistry"],
      source "seaglass-transformations/src/factory/mod.rs" "Factory category mapping for transformation families." ["FactoryCategory"],
      source "seaglass-steel/src/lib.rs" "Bounded Steel Lisp transformation spec and evaluator boundary." ["SteelTransformationSpec", "SteelEvalRequest", "evaluate_request"],
    ],
  },

  failure_families = {
    values = [
      "malformed runtime table",
      "invalid pipeline spec",
      "missing file",
      "invalid file policy",
      "invalid transform params",
      "missing node input",
      "invalid NodeUnmatched",
      "validation fail-mode abort",
      "writer failure",
      "unsupported data-output format rejection",
      "unsupported policy",
      "cache mismatch",
      "budget exhaustion",
      "provenance mismatch",
      "transcript expected failure",
      "unresolved refactor reference",
      "remote dependency mismatch",
      "invalid schema/type discovery metadata",
      "steel evaluator rejection",
    ],
    sources = [
      source "seaglass-pipeline/src/runtime/mod.rs" "Runtime request and file policy errors." ["RuntimeError"],
      source "seaglass-pipeline/src/runtime/table.rs" "Malformed runtime table errors." ["RuntimeTableError"],
      source "seaglass-pipeline/src/validation/pipeline.rs" "Pipeline validation and DAG errors." ["validate_pipeline"],
      source "seaglass-pipeline/src/executor/orchestrator.rs" "Execution/cache/budget failure surfacing." ["ExecutorError"],
      source "seaglass-cli/src/cli/pipeline/execution.rs" "CLI structured error mapping." ["map_runtime_error"],
      source "seaglass-pipeline/src/artifact_provenance.rs" "Typed artifact replay mismatch diagnostics." ["ArtifactReplayMismatch", "validate_replay"],
      source "seaglass-script-tools/src/transcript/runner.rs" "Expected-error transcript fixtures and failed assertion classification." ["StanzaOutcome", "EventKind"],
      source "seaglass-types/src/pipeline/refactor/session.rs" "Unresolved refactor reference diagnostics." ["UnresolvedRefactorReference", "diagnostics"],
      source "seaglass-types/src/pipeline/remote/dependency/sync.rs" "Remote dependency mismatch and stale/missing dependency errors." ["RemoteDependencySyncError"],
      source "seaglass-types/src/pipeline/schema/type/discovery.rs" "Schema/type discovery validation errors." ["SchemaTypeDiscoveryError"],
      source "seaglass-steel/src/lib.rs" "Steel evaluator diagnostics and unsupported-policy errors." ["SteelDiagnosticKind", "SteelBoundaryError"],
    ],
  },
} | FeatureInventory
