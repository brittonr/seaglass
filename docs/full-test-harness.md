# Full test harness matrix

Goal: make every Seaglass part testable through a named, executable rail without pretending one fast smoke test covers everything.

The source of truth is the typed Nickel matrix in [`full-test-harness.ncl`](full-test-harness.ncl). Historical checkpoint evidence is not distributed. Validate the matrix with:

```bash
scripts/check-full-test-harness-matrix.sh
```

## Layers

1. **Workspace crates** — every `Cargo.toml` workspace member must appear in the Nickel matrix.
2. **Positive and negative coverage** — each area must name happy-path coverage and fail-closed/error coverage.
3. **Cross-cutting rails** — browser, visual, live, property/stress, and release-readiness checks sit above crate-local tests.
4. **Failure handoff** — each area must say what evidence to attach when it fails.

## Core commands

Fast metadata check:

```bash
scripts/check-full-test-harness-matrix.sh --metadata-only
```

Generated rail-selection model (deterministic facts derived from the Nickel matrix):

```bash
scripts/check-full-test-harness-matrix.sh --model
```

Generated rail-selection report (executable commands, owner areas, coverage kinds, default-local status, evidence paths, and scope warnings):

```bash
scripts/check-full-test-harness-matrix.sh --report
```

The matrix checker also fails closed on reliable metadata drift: unsupported rail kinds, stale `Run with:` comments in scanned harness tests, and unclassified ignored tests whose reason cannot be mapped to a Nickel rail kind.

For `ui-web-platform-shell`, the Nickel matrix must explicitly split **fast component contracts** from **browser integration** in positive cases, negative cases, and failure handoff. Component rendering, props, disabled states, missing/malformed state, and pure viewmodel/display logic belong in fast component/unit rails; WASM boot, DOM focus, keyboard routing, file picker, canvas layout, persistence, visual rendering, and shell wiring stay in browser/visual rails.

Changed-file advisory guidance (scoped hints only, not readiness proof):

```bash
scripts/check-changed-test-selection.sh path/to/changed-file.rs
```

Nickel contract check for the matrix file:

```bash
nix run nixpkgs#nickel -- typecheck docs/full-test-harness.ncl
nix run nixpkgs#nickel -- export docs/full-test-harness.ncl --format json >/tmp/full-test-harness.json
```

Broad workspace rail:

```bash
env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run --workspace -P ci
```

Full browser harness requires an active OMP JavaScript Eval bridge, plus the app at `http://localhost:8090`. The default rail builds/starts/stops the app; direct `cargo nextest` does not:

```javascript
%load ./scripts/omp-browser-bridge.js
await runOmpBrowserRail({ command: ['./scripts/run-browser-e2e-default-rail.sh'] })
```

For the full ignored browser harness, first start `./scripts/serve-app.sh --daemon` (outside Eval), then use `await runOmpBrowserRail()` while the Eval cell stays active. The bridge's default nextest filter excludes the default-off `postgres_live`, `s3_live`, and `http_webhook_live` connector binaries and uses `--build-jobs 1`.

Browser preflight doctor can run as a bridge child after the app is started:

```javascript
await runOmpBrowserRail({ command: ['cargo', 'run', '-p', 'seaglass-test-harness', '--bin', 'browser-preflight-doctor', '--', '--artifact-root', 'target/test-artifacts/browser-preflight'] })
```

The preflight doctor is prerequisite/handoff evidence only. A passing report checks the local OMP bridge, app URL, storage probe, screenshot/console capture, artifact root, viewport, and stale Dioxus rebuild-overlay. It is not browser workflow coverage, visual regression evidence, broad browser/device evidence, dogfood readiness, VM app-HTTP readiness, or public-production readiness.

The native Nix check set does not execute interactive OMP JavaScript Eval workflows. A green Kiln/Nix result must not be treated as browser runtime proof. Execute the bridge-backed rail in an active operator Eval session and attach its `target/e2e-all/omp-browser/` logs.

Full interaction subset used for runtime optimization:

For a focused interaction subset under an active Eval bridge with the app already started:

```javascript
await runOmpBrowserRail({ command: ['cargo', 'nextest', 'run', '-p', 'seaglass-test-harness', '-E', 'test(interaction_) & not(binary(postgres_live) | binary(s3_live) | binary(http_webhook_live))', '--run-ignored', 'all', '--build-jobs', '1', '--test-threads', '1', '--no-fail-fast'] })
```

Advisory browser E2E scheduling metadata report:

```bash
scripts/check-browser-e2e-scheduling.sh --report
```

This report groups only tests whose isolation facts are explicit or derived. It remains advisory: no new parallel group is default-local, visual/file-picker/live/default-off groups stay serial, and missing or unsafe metadata fails closed.

Advisory timing profiler for the JSONL telemetry emitted by that harness:

```bash
scripts/profile-harness-timing.sh target/test-artifacts/timings.jsonl
```

This profiler is advisory only: it identifies slow tests, wait/action hotspots, lifecycle breakdowns, retry pressure, and timeout/error counts for optimization triage. The report sections are deterministic (`slow tests`, `slow operations and selectors`, `lifecycle breakdown`, and `retry pressure`) so reviewers can diff repeated runs. It is not a release-readiness pass/fail rail, and malformed, empty, or unsupported timing input fails closed instead of being silently ignored.

Dogfood aggregate:

```bash
scripts/dogfood-release-readiness.sh
```

Code coverage ratchet metadata check:

```bash
scripts/check-code-coverage-ratchet.sh --metadata-only
```

Stable browser selector contract:

```bash
scripts/check-testid-contract-rail.sh
```

Full code coverage measurement and ratchet gate:

```bash
scripts/check-code-coverage-ratchet.sh --run
```

This wraps `cargo llvm-cov nextest --workspace -P ci` and validates `target/coverage/summary.json` against [`code-coverage-ratchet.ncl`](code-coverage-ratchet.ncl). Raise thresholds to the observed whole-percent floor after green improvements; do not lower thresholds without documenting a scope change.

Standalone examples and their inventory/execution gates are not part of this public source distribution. Ordinary contract fixtures remain with their owning crates; the matrix records retained executable rails and failure handoffs rather than claiming coverage for excluded sample payloads.

## What this proves

- Every workspace member has a named test owner in the matrix.
- Default-local dogfood keeps a cheap metadata gate so new crates and retained surfaces cannot land without a test-harness mapping.
- Optional expensive rails stay explicit: browser matrix, VM/browser, P2P, live connectors, coverage ratchet, property/stress, and full ignored browser E2E.
- Public production remains out of scope unless a separate production readiness change supplies evidence.

## Adding a new Seaglass part

1. Add the workspace member or surface.
2. Add it to `docs/full-test-harness.ncl` under the right `workspace_areas` entry.
3. Name at least one executable rail, positive case, negative case, and failure handoff.
4. Run `scripts/check-full-test-harness-matrix.sh`.
5. If the part changes default dogfood support, also update `docs/dogfood-supported-surface.md` and `docs/dogfood-readiness-profiles.json`.
