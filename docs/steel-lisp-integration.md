# Steel Lisp integration boundary

Steel Lisp support is a staged Seaglass integration for bounded scripted transformations. The current implementation uses the Seaglass-owned `seaglass-steel` boundary crate for request, result, option, diagnostic, fingerprint, and evaluator metadata types. Product runtime entrypoints still reject Steel scripted transformations by default; callers must make an explicit per-request opt-in before any Steel source text is evaluated.

## Supported scope in this stage

- Native-first boundary types for scalar, row, and table-shaped script requests.
- Explicit evaluator budgets:
  - script bytes
  - input rows
  - output rows
  - nested value depth
- Stable BLAKE3 script fingerprints over:
  - fingerprint version
  - script text
  - declared output contract
  - evaluator options / allowlisted prelude version
- Structured diagnostics for parse, budget, forbidden-capability, type, runtime, and unsupported-policy failures.
- Default runtime policy rejection for Steel scripted transformations before script evaluation.
- Explicit runtime opt-in through `RuntimeExtensionPolicy::allow_steel_scripted_transformations(policy_fingerprint)` for the built-in evaluator path.
- Runtime cache/provenance identity that records script fingerprint, declared input/output schemas, evaluator version, prelude version, policy fingerprint, and a combined cache identity fingerprint.
- Opt-in `seaglass-pipeline` / `seaglass-runtime` test feature `steel-engine` for executing Steel scalar, row, and table fixtures through `seaglass-steel`.
- Product-facing runtime example `seaglass-runtime/examples/steel_runtime.rs`, whose example test runs scalar, row, and table Steel outputs when invoked with `--features steel-engine`.

## Runtime opt-in policy

Default runtime options use `RuntimeExtensionPolicy::default()`, whose Steel policy is `SteelRuntimePolicy::Reject`. A pipeline containing an enabled Steel scripted transformation returns a structured unsupported-policy error before evaluation unless the request opts into the built-in evaluator:

```rust
use seaglass_runtime::{ExecutionOptions, RuntimeExtensionPolicy};

let mut options = ExecutionOptions::new();
options.extension_policy =
    RuntimeExtensionPolicy::allow_steel_scripted_transformations("policy-v1");
```

The policy fingerprint is caller-owned and becomes part of the Steel runtime cache/provenance identity. Change it whenever the caller's Steel admission policy, approved prelude, or replay assumptions change.

Even with this opt-in, pipeline/runtime crates call only the `seaglass-steel` boundary. They do not import or call `steel-core` directly.

## Non-goals

Steel Lisp support is **not** currently any of the following:

- A dynamic plugin host.
- A package manager or user-installed module loader.
- A public untrusted-code sandbox.
- A replacement for Nickel-authored pipeline specs.
- A replacement for SQL expressions or built-in Rust transformations.
- A browser/WASM-supported runtime surface.
- A way to access connectors, credentials, filesystem paths, or host services.

## Unsupported host capabilities

Steel code must not receive ambient access to:

- filesystem reads/writes
- network clients or HTTP libraries
- process spawning or shell commands
- git operations
- wall-clock time or elapsed-time observation for semantic outputs
- randomness
- credentials or secret stores
- connector handles
- dynamic libraries
- Steel package/module search paths outside an allowlisted Seaglass prelude

If a future change grants any of these capabilities, it must specify the capability grant, support status, deterministic behavior, provenance impact, and negative tests first.

## Why this is not called “Steel plugins” yet

The existing plugin-system spec says Seaglass does not currently ship a production plugin host, dynamic loader, or external plugin runtime. Calling this surface “Steel plugins” would imply broader support than exists. Until a separate plugin-host change lands, Steel is a bounded built-in evaluator / scripted transformation path only.

## Promotion checklist

Before Steel-backed scripts can be broader release-ready runtime features, a follow-up must add:

1. Browser/WASM support decision or explicit target-specific exclusion.
2. Release-gate coverage beyond the focused Steel/runtime fixtures and runtime matrix checker.
3. Any plugin-host work as a separate change with its own dynamic loading, capability, provenance, and sandbox requirements.
