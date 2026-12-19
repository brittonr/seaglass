"""
Seaglass Plugin — Python Template (Draft)

Current workspace ships shared limits, registry hardening, staged ABI/SDK/
conformance helpers, and selected local provider-boundary slices. It does not
ship a production dynamic plugin host or marketplace install path.

Canonical Rust source of truth for supported ABI payloads and conformance:
    seaglass-plugin-sdk re-exports seaglass-registry-model ABI types
    cargo test -p seaglass-plugin-sdk

Default safe vocabulary: manifest -> validate -> declarative transform plan.
Legacy TransformCommand execution is illustrative only and is not a supported
production host path until a separate host-runtime package promotes it.
"""

import extism
import json

PLUGIN_ABI_VERSION = "seaglass.plugin-abi.v1"
PROVIDER_NAME = "python-template-provider"
PROVIDER_VERSION = "0.1.0"
OPERATION_NAME = "add_greeting"
PURE_TRANSFORM_PLAN = "pure_transform_plan"

MAX_CHAIN_LENGTH = 256
# Documented draft limits. Host-side recursive enforcement belongs to runtime
# admission code and future template-specific conformance rails.
MAX_NESTING_DEPTH = 16
MAX_BATCH_VALUES_PER_PLUGIN_CALL = 65536


def build_chain_command(commands):
    if not isinstance(commands, list):
        return {"status": "error", "error": "Chain command must be a list"}
    if len(commands) > MAX_CHAIN_LENGTH:
        return {
            "status": "error",
            "error": f"Chain length {len(commands)} exceeds MAX_CHAIN_LENGTH ({MAX_CHAIN_LENGTH})",
        }
    return {"status": "success", "command": {"Chain": commands}}


def string_parameter(name, required, description):
    return {
        "name": name,
        "value_type": {"type": "string"},
        "required": required,
        "description": description,
        "default_value": None,
    }


def same_as_input_schema_ref():
    return {"type": "same_as_input"}


def manifest():
    return {
        "abi_version": PLUGIN_ABI_VERSION,
        "provider": {
            "name": PROVIDER_NAME,
            "version": PROVIDER_VERSION,
            "display_name": "Python template provider",
            "description": "Draft declarative transform-plan provider template",
            "adapter": "extism_wasm",
            "capabilities": [PURE_TRANSFORM_PLAN],
        },
        "operations": [
            {
                "name": OPERATION_NAME,
                "display_name": "Add greeting column",
                "description": "Adds one literal greeting column through host-owned lowering",
                "parameter_schema": {
                    "fields": [string_parameter("value", True, "Greeting literal value")],
                    "allow_extra": False,
                },
                "input_schema": {"type": "any"},
                "output_schema": same_as_input_schema_ref(),
                "capabilities": [PURE_TRANSFORM_PLAN],
                "deterministic": True,
            }
        ],
        "source_endpoints": [],
        "sink_endpoints": [],
    }


def validate_response(request):
    return {
        "valid": True,
        "output_schema": request.get("input_schema"),
        "diagnostics": [],
        "requested_capabilities": [PURE_TRANSFORM_PLAN],
    }


def plan_response(request):
    params = request.get("params", {})
    value = params.get("value", {"type": "string", "value": "hello"})
    return {
        "plan": {
            "steps": [
                {
                    "id": "add-greeting",
                    "op": "add_literal_column",
                    "args": {"name": "greeting", "value": value},
                }
            ],
            "output_schema": same_as_input_schema_ref(),
            "required_capabilities": [PURE_TRANSFORM_PLAN],
        },
        "diagnostics": [],
    }


@extism.plugin_fn
def seaglass_manifest():
    """Return PluginManifest-shaped JSON for offline conformance."""
    extism.output_str(json.dumps(manifest()))


@extism.plugin_fn
def seaglass_validate():
    """Validate parameters and schema without reading data or host resources."""
    request = json.loads(extism.input_str() or "{}")
    extism.output_str(json.dumps(validate_response(request)))


@extism.plugin_fn
def seaglass_plan():
    """Return a bounded declarative TransformPlan for host-owned lowering."""
    request = json.loads(extism.input_str() or "{}")
    extism.output_str(json.dumps(plan_response(request)))
