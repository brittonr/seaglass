// Seaglass Plugin — JavaScript Template
//
// Draft template only. Current workspace ships shared limits, registry hardening,
// staged ABI/SDK/conformance helpers, and selected local provider-boundary slices.
// It does not ship a production dynamic plugin host or marketplace install path.
//
// Canonical Rust source of truth for supported ABI payloads and conformance:
//   seaglass-plugin-sdk re-exports seaglass-registry-model ABI types
//   cargo test -p seaglass-plugin-sdk
//
// Default safe vocabulary: manifest -> validate -> declarative transform plan.
// Legacy TransformCommand execution is illustrative only and is not a supported
// production host path until a separate host-runtime package promotes it.

const PLUGIN_ABI_VERSION = "seaglass.plugin-abi.v1";
const PROVIDER_NAME = "javascript-template-provider";
const PROVIDER_VERSION = "0.1.0";
const OPERATION_NAME = "add_greeting";
const PURE_TRANSFORM_PLAN = "pure_transform_plan";

const MAX_CHAIN_LENGTH = 256;
// Documented draft limits. Host-side recursive enforcement belongs to runtime
// admission code and future template-specific conformance rails.
const MAX_NESTING_DEPTH = 16;
const MAX_BATCH_VALUES_PER_PLUGIN_CALL = 65536;

function chainLengthError(length) {
  return {
    status: "error",
    error: `Chain length ${length} exceeds MAX_CHAIN_LENGTH (${MAX_CHAIN_LENGTH})`,
  };
}

function buildChainCommand(commands) {
  if (!Array.isArray(commands)) {
    return { status: "error", error: "Chain command must be an array" };
  }
  if (commands.length > MAX_CHAIN_LENGTH) {
    return chainLengthError(commands.length);
  }
  return { status: "success", command: { Chain: commands } };
}

function stringParameter(name, required, description) {
  return {
    name,
    value_type: { type: "string" },
    required,
    description,
    default_value: null,
  };
}

function sameAsInputSchemaRef() {
  return { type: "same_as_input" };
}

function manifest() {
  return {
    abi_version: PLUGIN_ABI_VERSION,
    provider: {
      name: PROVIDER_NAME,
      version: PROVIDER_VERSION,
      display_name: "JavaScript template provider",
      description: "Draft declarative transform-plan provider template",
      adapter: "extism_wasm",
      capabilities: [PURE_TRANSFORM_PLAN],
    },
    operations: [
      {
        name: OPERATION_NAME,
        display_name: "Add greeting column",
        description: "Adds one literal greeting column through host-owned lowering",
        parameter_schema: {
          fields: [stringParameter("value", true, "Greeting literal value")],
          allow_extra: false,
        },
        input_schema: { type: "any" },
        output_schema: sameAsInputSchemaRef(),
        capabilities: [PURE_TRANSFORM_PLAN],
        deterministic: true,
      },
    ],
    source_endpoints: [],
    sink_endpoints: [],
  };
}

function validateResponse(request) {
  return {
    valid: true,
    output_schema: request.input_schema || null,
    diagnostics: [],
    requested_capabilities: [PURE_TRANSFORM_PLAN],
  };
}

function planResponse(request) {
  const params = request.params || {};
  const value = params.value || { type: "string", value: "hello" };
  return {
    plan: {
      steps: [
        {
          id: "add-greeting",
          op: "add_literal_column",
          args: {
            name: "greeting",
            value,
          },
        },
      ],
      output_schema: sameAsInputSchemaRef(),
      required_capabilities: [PURE_TRANSFORM_PLAN],
    },
    diagnostics: [],
  };
}

/** Return PluginManifest-shaped JSON for offline conformance. */
function seaglass_manifest() {
  Host.outputString(JSON.stringify(manifest()));
}

/** Validate parameters and schema without reading data or host resources. */
function seaglass_validate() {
  const request = JSON.parse(Host.inputString() || "{}");
  Host.outputString(JSON.stringify(validateResponse(request)));
}

/** Return a bounded declarative TransformPlan for host-owned lowering. */
function seaglass_plan() {
  const request = JSON.parse(Host.inputString() || "{}");
  Host.outputString(JSON.stringify(planResponse(request)));
}

module.exports = {
  seaglass_manifest,
  seaglass_validate,
  seaglass_plan,
  buildChainCommand,
  MAX_NESTING_DEPTH,
  MAX_BATCH_VALUES_PER_PLUGIN_CALL,
};
