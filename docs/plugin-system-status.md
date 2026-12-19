# Plugin system status

Seaglass has a deterministic transformation-registry foundation and provider ABI model. It does not currently ship a production plugin host, dynamic external plugin loader, plugin marketplace, or public untrusted-code execution surface.

## Status matrix

| Surface | Status | Current support boundary | Not supported today |
| --- | --- | --- | --- |
| Built-in transformation registry | shipped | Rust-owned built-in transformations expose deterministic metadata, parameter validation, and expression construction through the current registry/factory APIs. Duplicate names and capacity overflow fail closed. | This is not dynamic third-party plugin installation. |
| Provider ABI model | staged | Backend-neutral model types describe manifests, provider metadata, capabilities, validation, plans, data-plane payloads, source/sink endpoints, receipts, and structured errors. | The ABI model alone does not load or execute arbitrary external providers. |
| Declarative transform-plan provider rail | supported bounded rail | Declarative providers may expose manifest, validate, and bounded `TransformPlan` payloads that the host validates, lowers, and records through explicit policy/conformance evidence. | This does not include dynamic loading, untrusted artifact execution, direct data-plane access, source/sink/materialized providers, marketplace install, or authority-bearing capabilities. |
| Static native source/sink provider foundations | shipped for local-only slices | Local file and local DuckDB provider-boundary slices exercise host-approved source/sink requests with explicit capabilities and receipts. | No production connector catalog breadth, credentials, network access, cloud/object-store support claim, or browser DuckDB-Wasm support is implied. |
| Draft JS/Python/Nickel templates | draft | `plugin-templates/` describe the canonical manifest/validate/declarative-plan ABI vocabulary plus legacy command-limit guard examples. | Templates are not a supported production plugin runtime or install path. |
| Built-in Steel scripted transformations | staged opt-in evaluator | Native runtime entrypoints can opt into the Seaglass-owned Steel evaluator path behind `RuntimeExtensionPolicy::allow_steel_scripted_transformations(...)`; default policy rejects before evaluation. | Steel is not external plugin hosting, a package manager, arbitrary module loading, browser/WASM support, or public untrusted-code sandboxing. |
| Plugin SDK, conformance runner, and operator status | staged draft | `seaglass-plugin-sdk` provides typed ABI builders, fixture helpers, offline `seaglass-plugin-conformance` checks, and redaction-safe fixture status output for manifest/validate/plan fixtures. | This is not a public compatibility promise for arbitrary external plugins; conformance evidence is required before promotion. |
| Plugin host shell and trust lockfile | staged draft | `seaglass-plugin-host` models lockfile/policy/budget admission and a runtime-adapter seam with fake-runtime tests. Lockfile and trust-evaluator records pin provider identity, ABI, product kind, artifact and manifest BLAKE3 fingerprints, policy fingerprint, runtime budget identity, signature identity, support status, and revocation state before runtime construction. | No dynamic loader, marketplace install, ambient host functions, remote key discovery, or untrusted-code execution support is shipped. |
| Dynamic loader and marketplace install | future work | Separate packages must promote dynamic loading, sandbox integration, and marketplace workflows before docs describe them as supported. | Current docs must not claim arbitrary external plugin installation, dynamic untrusted-code hosting, ambient filesystem/network grants, or marketplace loading. |

## Canonical product-kind taxonomy

The Rust ABI model exposes these names through `seaglass_registry_model::abi::ProductKind`. Use the same labels in docs, diagnostics, receipts, and UI copy.

| Product kind | Default policy | Status label |
| --- | --- | --- |
| `static native built-in` | Allow Seaglass-owned compiled behavior. | shipped |
| `declarative transform-plan provider` | Allow plan construction only; host owns validation and lowering. | staged |
| `materialized data provider` | Require explicit materialized-run approval and bounded data-plane validation. | staged |
| `source provider` | Require explicit source-read authority plus any filesystem/network/credential grants. | staged |
| `sink provider` | Require explicit sink-write authority plus any filesystem/network/credential/transaction grants. | staged |
| `built-in Steel evaluator` | Reject by default unless the request opts into the built-in evaluator policy. | staged |

## ABI version policy

The current provider ABI is `seaglass.plugin-abi.v1`. Conformance, status, and docs use one support-state vocabulary: `current`, `compatible`, `deprecated`, `removed`, `downgrade_rejected`, `future_unknown`, and `malformed`.

Current versions pass without diagnostics. Compatible and deprecated versions may pass with stable warning diagnostics and should be migrated to the current ABI before promotion. Removed, downgraded, unknown future, and malformed versions fail closed before admission. Deterministic migration helpers operate only on already-decoded manifest data and never load plugin artifacts or execute provider code.

## Declarative plan policy

The default provider-plugin runtime policy is declarative: a provider may validate parameters and return a bounded `TransformPlan`, but it does not receive input rows or data-plane payloads. The host validates the plan, checks requested capabilities, and lowers the supported declarative slice: `RenameColumn`, `RemoveColumn`, `ReorderColumns`, `AddLiteralColumn`, schema-checked `Project`, and allowlisted `FilterExpr`.

`MaterializedRun`, source, sink, filesystem, network, credential, cache, clock, and other authority-bearing capabilities require explicit host policy grants. Unsupported plan operations, duplicate step identities, over-limit plans, or capability escalation fail before backend mutation.

## Host policy and limits

The ABI model exposes `HostPluginPolicy` for deny-by-default capability admission. A provider call is admitted only when provider manifest capabilities, operation/endpoint capabilities, request capabilities, and host policy capabilities agree. Denials identify the capability class, not raw credentials, payloads, or unrestricted endpoint material.

Host-owned admission also validates decoded plugin command/value output against shared command chain, nesting, and batch limits. Runtime shells that support timeout, fuel, memory, or output-size budgets must pass explicit `PluginRuntimeBudgets`; unconfigured or zero budgets fail validation instead of silently granting unbounded execution.

## Production trust flow

Plugin trust decisions are deterministic over already-gathered host evidence. The pure evaluator receives the decoded manifest, artifact and manifest BLAKE3 fingerprints, signed-manifest identity, signing-key identity, lockfile entry, host policy fingerprint, runtime budget identity, lifecycle state, and revocation/freshness state. It returns stable admitted, unsigned, tampered, stale, revoked, policy-mismatch, update-review-required, lifecycle-rejected, or unsupported states with redaction-safe diagnostic codes and next steps.

Updates are modeled as new trust decisions. If the previous lockfile entry and proposed entry differ in version, ABI, artifact hash, manifest hash, capabilities, policy fingerprint, runtime budget identity, or signature identity, the evaluator requires explicit update review instead of silently admitting the changed plugin.

Plugin lifecycle and rollback decisions are also pure. Lockfile records carry active, disabled, quarantined, revoked, rollback-pending, rolled-back, or failed-rollback state. Disabled, quarantined, revoked, pending-rollback, and failed-rollback entries deny admission before runtime construction while preserving receipt IDs, diagnostic codes, prior/restored versions, and rollback correlation IDs for redaction-safe audit output. Rollback eligibility requires current policy approval, a previous trusted lockfile entry, a different provider version, and preserved evidence before returning a rolled-back target state.

Plugin observability uses pure event construction before any telemetry backend. Event kinds cover admission, trust, capability, runtime, budget, adapter, receipt, cache, and status outcomes. Labels are limited to provider identity, product kind, operation, capability risk class, support state, and decision code; endpoint-, token-, credential-, password-, payload-, and URL-shaped values are replaced with deterministic BLAKE3-backed redaction handles. Status summaries reuse the same redaction path for last success, last failure, denied capability, budget exhaustion, adapter health, receipt, cache, and next-step hints.

Supply-chain metadata is modeled as explicit provenance and SBOM evidence: source repository/revision/fingerprint, build system/builder/build ID/reproducibility state, dependency inventory, license summary, vulnerability scan state/freshness, attestation fingerprint, and generated-at metadata. Promoted policies can require evidence, reproducible builds, allowed licenses, fresh scans, and vulnerability-free results; missing, malformed, license-denied, stale, vulnerable, or nonreproducible evidence fails closed with stable provenance diagnostics. Status/catalog summaries redact untrusted repository, builder, license, and fingerprint-like strings through the same observability redaction helpers.

Permission review compares installed and proposed plugin facts with a pure redaction-safe diff. The diff covers provider identity, version, artifact hash, manifest hash, policy fingerprint, runtime budget identity, capabilities, endpoint handles, secret handles, product kind, adapter, and provenance state. Added capabilities, endpoints, and secret handles are grouped by risk class and mark the update as authority-expanded; changed policy or runtime-budget identities require review. Admission/update shells can fail closed with `plugin_permission_review_required` unless authority expansion was explicitly approved.

Schema evolution review classifies plugin-declared table and endpoint schema changes without shell state. Nullable additions and known type widenings are compatible; renames, nullability relaxation, ordering changes, endpoint changes, and semantic-version/schema mismatches are warnings; required additions, removals, type narrowing, incompatible type changes, and nullability restriction are breaking. Warning changes require review before admission, and breaking changes require both explicit review and migration evidence before the schema gate admits an upgrade.

Catalog metadata is a browsing-only layer, not install or trust. Catalog entries describe provider identity, version, product kind, support status, capability risk labels, endpoint summaries, provenance summaries, documentation links, examples, compatibility, and install prerequisites without carrying runtime artifact references. Validation rejects malformed identity fields, hidden authority risk labels, forbidden artifact references, and support overclaims; list/detail rendering uses the same redaction helpers and states that catalog browsing does not load or execute plugin code.

Secret and endpoint handling is handle-first. Plugin-facing ABI surfaces carry `PluginSecretHandle` IDs with scope/purpose metadata, and runtime shells may resolve them only after trust, policy, credential-capability, and budget admission all succeed. Endpoint identity separates raw references from redacted BLAKE3-backed identities and optional safe labels. Status, diagnostics, receipts, logs, cache identity material, and UI state use one classifier/redactor for credential-, endpoint-, payload-, token-, header-, URL-, database-URL-, object-store-, and secret-shaped values.

Sink providers must declare write semantics before sink authority is admitted. The ABI model recognizes dry-run-only, idempotent-upsert, append-with-idempotency-key, transactional-commit, compensating-rollback, and unsupported modes. Validation rejects unsupported modes, retry without idempotency, missing dry-run/commit/rollback declarations, and ambiguous rollback claims. Sink receipts correlate dry-run, commit, retry, rollback, and final attempts with run IDs, attempt IDs, parent attempts, scoped idempotency keys, and redacted payload identities; this does not imply exactly-once behavior unless the declaration and host support prove it.

Compatibility is defined by an explicit matrix consumed by conformance tests and docs. The matrix covers ABI versions, product kinds, capability risk classes, plan operations, endpoint modes, and runtime adapters with supported, staged, denied, or future states plus stable diagnostic codes and fixture references. Drift validation requires positive fixtures for supported entries, negative fixtures for staged/denied/future entries, and docs labels that match the same support vocabulary.

Replay is deterministic only when the shell supplies complete receipt, provider, artifact, manifest, policy, runtime-budget, input schema, input data/fixture, operation, endpoint, and capability evidence. The replay core reconstructs a comparable request identity, re-checks trust/policy/compatibility/budget flags, denies unapproved policy drift or authority-bearing replay, and redacts endpoint/input material before status or receipt comparison.

Sandbox promotion depends on deterministic adversarial coverage. The abuse taxonomy covers filesystem, network, environment, clock, cache, oversized payload, command-depth, memory, CPU/fuel, panic, diagnostic-flood, log-flood, and malformed-output fixtures. Promotion to supported runtime phases is blocked unless the abuse rail passes with stable redaction-safe diagnostics.

Policy profiles are authored as typed Nickel metadata in `docs/plugin-policy-profiles.ncl` and consumed by Rust as checked runtime artifacts. Built-ins include custom-deny-all, local-only, CI-safe, production-readonly, production-source, and production-sink. Every profile requires trust evidence, has bounded runtime budgets, gets a deterministic BLAKE3 fingerprint for status/receipt/conformance reporting, and denies authority-bearing capabilities unless the selected profile explicitly grants them.

Dynamic loading is gated by explicit phases, not a global enable switch. The shipped phase is declarative transform-plan providers. Sandboxed runtime adapters, materialized providers, source providers, and sink providers remain staged, and marketplace install remains future. Loader shells must call the pure phase gate before artifact open/runtime startup; missing trust, policy, sandbox, budget, receipt, or compatibility evidence denies the phase with stable status labels that prevent support overclaims.

Plugin SDK authoring is a guided shell over pure builders and validators. `seaglass-plugin-conformance` now exposes init, fixture, validate, conformance, status, authoring-status, schema, and explain workflows. Generated scaffolds and fixtures reuse the canonical ABI model vocabulary, schema inventory reports fields/capabilities/limits/diagnostic codes from Rust, and template drift checks fail when templates omit source-of-truth tokens.

## Provider-backed execution seam

`seaglass-pipeline::provider_boundary` now exposes an explicit provider transform route. Built-in transformations remain on the existing executor path unless the caller selects the provider-backed route. When selected, the host resolves provider metadata, builds `ValidateRequest` and `PlanRequest` from pipeline parameters and schema facts, admits capabilities through `HostPluginPolicy`, lowers accepted `TransformPlan` values with host-owned schema lowering, and emits provider-aware receipt/cache material.

Provider-backed cache identity includes provider, ABI, operation, parameters, transform index, validated plan hash, plugin artifact hash, manifest fingerprint, policy fingerprint, runtime budget identity, adapter/runner fingerprints, input schema/data hashes, capabilities, and cache decision. Receipt helpers record those values as explicit receipt fields and redact credential/endpoint-shaped references with BLAKE3 hashes instead of raw secret material. Cache eligibility defaults to `NotEligible` with a stable denial reason for materialized, source, sink, network, clock, credential, and cache capabilities unless explicit policy marks the operation cache-safe.

## Registry adapter isolation

`seaglass-transform-registry` is a connector-neutral core with no concrete adapter features or vendor clients. Select narrow owners explicitly: `seaglass-connector-local-file`, `seaglass-connector-duckdb`, `seaglass-connector-sqlite`, `seaglass-connector-s3`, `seaglass-connector-postgres`, `seaglass-connector-http-webhook`, and `seaglass-provider-extism`. Composition roots depend only on the connectors they enable.

## Current extension guidance

Use built-in transformations, the typed pipeline/runtime APIs, the staged SDK/conformance fixtures, and documented local provider-boundary examples for current Seaglass work. Treat `plugin-templates/` as draft protocol sketches, not production extension points. Treat Steel as a bounded built-in evaluator path that is rejected by default and opt-in per request when the caller owns the policy fingerprint.

When adding docs or examples for plugin-like behavior, label each claim as shipped, staged, draft, compatibility-only, unsupported, or future. If wording mentions dynamic loading, external plugins, Steel, filesystem/network authority, credentials, or untrusted code, it must also state the current support boundary or future-work status.
