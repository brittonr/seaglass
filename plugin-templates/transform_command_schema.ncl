# Seaglass Plugin Protocol — Nickel Contracts
#
# Draft template only. Current workspace ships shared limits, registry hardening,
# staged ABI/SDK/conformance helpers, and selected local provider-boundary
# slices. It does not ship a production dynamic plugin host or marketplace
# install path.
#
# Canonical Rust source of truth for supported ABI payloads and conformance:
#   seaglass-plugin-sdk re-exports seaglass-registry-model ABI types
#   cargo test -p seaglass-plugin-sdk
#
# Default safe vocabulary: manifest -> validate -> declarative transform plan.
# Legacy TransformCommand execution is illustrative only and is not a supported
# production host path until a separate host-runtime package promotes it.
#
# Command limits:
#   - chain length <= 256
#   - nesting depth <= 16
#   - parameters per transformation <= 32
#   - batch values per plugin call <= 65536

let MAX_CHAIN_LENGTH = 256 in
let MAX_NESTING_DEPTH = 16 in
let MAX_PARAMETERS_PER_TRANSFORMATION = 32 in
let MAX_BATCH_VALUES_PER_PLUGIN_CALL = 65536 in
let PLUGIN_ABI_VERSION = "seaglass.plugin-abi.v1" in
let PURE_TRANSFORM_PLAN = "pure_transform_plan" in
let ProviderCapability = String in
let AbiValue = Dyn in
let TableSchemaRef = {
  type | String,
  value | Dyn | optional,
} in
let FieldSchema = {
  name | String,
  data_type | { type | String, inner | Dyn | optional },
  nullable | Bool,
} in
let TableSchema = {
  fields | Array FieldSchema,
} in
let ParameterField = {
  name | String,
  value_type | { type | String, items | Dyn | optional },
  required | Bool,
  description | String,
  default_value | AbiValue | optional,
} in
let ParameterSchema = {
  fields | Array ParameterField,
  allow_extra | Bool,
} in
let OperationMetadata = {
  name | String,
  display_name | String,
  description | String,
  parameter_schema | ParameterSchema,
  input_schema | TableSchemaRef,
  output_schema | TableSchemaRef,
  capabilities | Array ProviderCapability,
  deterministic | Bool,
} in
let ProviderMetadata = {
  name | String,
  version | String,
  display_name | String,
  description | String,
  adapter | String,
  capabilities | Array ProviderCapability,
} in
let PluginManifest = {
  abi_version | String,
  provider | ProviderMetadata,
  operations | Array OperationMetadata,
  source_endpoints | Array Dyn,
  sink_endpoints | Array Dyn,
} in
let AbiDiagnostic = {
  severity | String,
  code | String | optional,
  message | String,
} in
let ValidateResponse = {
  valid | Bool,
  output_schema | TableSchema | optional,
  diagnostics | Array AbiDiagnostic,
  requested_capabilities | Array ProviderCapability,
} in
let TransformPlanStep = {
  id | String,
  op | String,
  args | Dyn | optional,
} in
let TransformPlan = {
  steps | Array TransformPlanStep,
  output_schema | TableSchemaRef,
  required_capabilities | Array ProviderCapability,
} in
let PlanResponse = {
  plan | TransformPlan | optional,
  diagnostics | Array AbiDiagnostic,
} in
{
  limits = {
    max_chain_length = MAX_CHAIN_LENGTH,
    max_nesting_depth = MAX_NESTING_DEPTH,
    max_parameters_per_transformation = MAX_PARAMETERS_PER_TRANSFORMATION,
    max_batch_values_per_plugin_call = MAX_BATCH_VALUES_PER_PLUGIN_CALL,
  },

  validate_chain = fun commands =>
    if std.array.length commands <= MAX_CHAIN_LENGTH then
      { ok = true }
    else
      {
        ok = false,
        error = "Chain length exceeds max_chain_length (256)",
      },

  build_chain_response = fun commands =>
    if std.array.length commands <= MAX_CHAIN_LENGTH then
      {
        status = "success",
        command = { Chain = commands },
      }
    else
      {
        status = "error",
        error = "Chain length exceeds max_chain_length (256)",
      },

  TableSchemaRef = TableSchemaRef,
  FieldSchema = FieldSchema,
  TableSchema = TableSchema,
  ParameterField = ParameterField,
  ParameterSchema = ParameterSchema,
  OperationMetadata = OperationMetadata,
  ProviderMetadata = ProviderMetadata,
  PluginManifest = PluginManifest,
  ValidateResponse = ValidateResponse,
  TransformPlan = TransformPlan,
  PlanResponse = PlanResponse,

  example_manifest | PluginManifest = {
    abi_version = PLUGIN_ABI_VERSION,
    provider = {
      name = "nickel-template-provider",
      version = "0.1.0",
      display_name = "Nickel template provider",
      description = "Draft declarative transform-plan provider template",
      adapter = "extism_wasm",
      capabilities = [PURE_TRANSFORM_PLAN],
    },
    operations = [
      {
        name = "add_greeting",
        display_name = "Add greeting column",
        description = "Adds one literal greeting column through host-owned lowering",
        parameter_schema = {
          fields = [
            {
              name = "value",
              value_type = { type = "string" },
              required = true,
              description = "Greeting literal value",
              default_value = null,
            },
          ],
          allow_extra = false,
        },
        input_schema = { type = "any" },
        output_schema = { type = "same_as_input" },
        capabilities = [PURE_TRANSFORM_PLAN],
        deterministic = true,
      },
    ],
    source_endpoints = [],
    sink_endpoints = [],
  },

  example_validate_response | ValidateResponse = {
    valid = true,
    output_schema = { fields = [] },
    diagnostics = [],
    requested_capabilities = [PURE_TRANSFORM_PLAN],
  },

  example_plan_response | PlanResponse = {
    plan = {
      steps = [
        {
          id = "add-greeting",
          op = "add_literal_column",
          args = {
            name = "greeting",
            value = { type = "string", value = "hello" },
          },
        },
      ],
      output_schema = { type = "same_as_input" },
      required_capabilities = [PURE_TRANSFORM_PLAN],
    },
    diagnostics = [],
  },
}
