# Dogfood supported surface

This page defines what Seaglass currently supports for **internal dogfooding**. It is not a public production SLA.

Support labels:

- **supported** — covered by a current required dogfood gate and has failure handoff instructions below.
- **preview** — usable by maintainers, but not required for a dogfood promotion.
- **experimental** — may be useful for development; do not depend on it for dogfood work.
- **unsupported** — explicitly outside the dogfood surface.

## Support matrix

<!-- dogfood-support-matrix:start -->
| Surface | Label | Evidence | Failure / rollback handoff |
| --- | --- | --- | --- |
| Headless `seaglass-run` batch workflow (`.ncl` + CSV input/output) | supported | `scripts/dogfood-release-readiness.sh`; `examples/audit-receipts/`; archived `prove-headless-runner-dogfood-receipts` evidence | Keep `--report-json`, `--audit-receipt`, input/pipeline files, output or partial-output context, command args, and log output; rerun with cache disabled or in a fresh temp dir before filing. |
| Audit receipts and report JSON for success, validation failure, execution failure, output handoff, cache miss/hit | supported | `cargo test -p seaglass-cli --test audit_receipt_acceptance`; `docs/operator-audit-receipts.md` | Attach summary JSON and receipt JSON; for failures include `failed_phase`, receipt path, unavailable-output reason, and exact command. |
| Output path authority for untrusted pipeline/export paths | supported | `scripts/check-output-path-authority.sh`; archived `type-output-path-authority` evidence | If an output is rejected, attach the pipeline/export config and use a shell-owned output path instead of embedding host authority in the pipeline. |
| Generated artifacts and build plan freshness | supported | `scripts/check-generated-artifacts.sh`; CI generated-artifact gate | Rerun the checker, inspect generated drift, and include the generated diff with the report instead of hand-editing generated files. |
| Full test harness matrix for every workspace member and cross-cutting rail | supported | `scripts/check-full-test-harness-matrix.sh`; `docs/full-test-harness.md`; `docs/full-test-harness.ncl` | If a crate or surface is missing, add a matrix row with executable rail, positive case, negative case, and failure handoff before claiming coverage. |
| Example fixture inventory and execution coverage for every `examples/**/*.ncl` fixture | supported | `scripts/check-example-fixture-coverage.sh`; `scripts/check-example-fixture-execution.sh`; `docs/example-fixture-coverage.ncl`; `docs/full-test-harness.md` | If a fixture is missing, add it to the manifest with its positive, negative, inventory-only, executable, or expected-runtime-failure owner before claiming example coverage. |
| Code coverage ratchet over the workspace nextest CI profile | supported | `scripts/check-code-coverage-ratchet.sh`; `docs/code-coverage-ratchet.ncl`; `docs/full-test-harness.md` | Attach `target/coverage/summary.json`, observed line/function/region percentages, and any threshold ratchet update; do not lower thresholds without a documented generated-code/tooling scope change. |
| Browser dogfood UI smoke for the shared uppercase fixture | supported | `scripts/check-dogfood-ui-parity-smoke.sh`; `docs/dogfood-ui-parity-smoke.md`; archived `add-dogfood-ui-parity-smoke` evidence | Attach screenshot/DOM or harness artifacts, browser/WASM context, fixture id, workflow step, and console/log output. |
| WASM shell helpers for storage, theme, and clipboard boundaries | supported | `scripts/check-wasm-shell-harness.sh` | Attach wasm-shell harness log and browser console context; retry in a clean profile/localStorage state. |
| Rust embedded in-memory runtime facade | preview | `docs/embedded-runtime.md`; runtime facade tests; `docs/dogfood-readiness-profiles.json` keeps it outside default-local promotion | Attach request shape, runtime error variant, receipt if available, and minimal fixture. |
| Booted VM/app matrix | supported | `scripts/check-dogfood-vm-app-matrix.sh` over current captured evidence; capture via `scripts/capture-dogfood-vm-app-matrix.sh`; profile `vm-app-matrix`; bounded `nixos-app-http-smoke` only | Attach `vm-app-smoke.json`, VM boot log, app startup log, fetched HTTP root, and Nix build log. No browser DOM or screenshot claim; use separate OMP browser rails. |
| Configured OMP browser matrix | supported | `docs/dogfood-browser-matrix-readiness.md`; `docs/dogfood-browser-matrix-readiness.json`; capture via `scripts/capture-dogfood-browser-matrix.sh` under active OMP Eval bridge; profile `browser-matrix`; target `desktop-omp-1280x800` only | Attach fresh `browser-matrix-summary.json`, DOM/PNG/log artifacts, viewport, OMP bridge status, and visual-editor result. Historical Chromium-ABP receipts are not valid evidence for this rail. |
| Browser visual editor beyond the shared dogfood fixture | supported | `scripts/check-dogfood-browser-visual-editor.sh`; profile command: scripts/check-dogfood-readiness-profile.sh --profile browser-visual-editor; not required by `default-local`; broad `browser-matrix` now has its own configured-target evidence gate | Attach the checker transcript, visual regression artifacts under `target/test-artifacts/` when failures occur, browser/WASM context, fixture id, workflow step, and console/log output. |
| Tabular file source/sink matrix (`CSV`, native `Parquet`, bounded native `JSON`/`NDJSON`, native `.xlsx`/BIFF8 `.xls`, generated and explicitly mapped source `XML`) | supported | `docs/tabular-file-io-support-matrix.md`; `cargo test -p seaglass-pipeline --test pipeline_io_matrix`; `cargo test -p seaglass-data-io --lib` | Attach runtime matrix/readback output, source/sink format, platform, receipt file-artifact facts and exact unsupported boundary. External JSON/XML source selectors are explicit and in-memory only; `.xlsm`, arbitrary XML, browser/remote host paths, formula/macro/style fidelity and public-production Excel remain unsupported. |
| Additional file formats beyond the receipt fixture CSV path (`JSON`, `Parquet`, generated-shape `XML`, native `.xlsx`, compatibility `.json`/`.sg`) | supported | `scripts/check-dogfood-file-format-matrix.sh`; profile command: scripts/check-dogfood-readiness-profile.sh --profile file-format-matrix; not required by `default-local` | This gate covers the listed fixtures only. Native `.xls` roundtrip, explicit external JSON/XML mapping and provider-host authorization have separate matrix/parser/CLI tests; do not infer these new behaviors from the older checker. Attach the relevant focused test transcript when diagnosing those paths. |
| Cache acceleration and skip-unchanged optimization | supported | `scripts/check-dogfood-cache-regression.sh`; profile command: scripts/check-dogfood-readiness-profile.sh --profile cache-regression; not required by `default-local` | Attach the checker transcript, cache directory path policy, receipt cache fields, hit/miss counts, and disabled-cache or fresh-cache rerun transcript when isolating blockers. |
| Content-addressed pipeline provenance, executable transcripts, refactor diagnostics, explicit capability audit, remote-sync preconditions, and schema/type discovery metadata | supported | `seaglass-pipeline/tests/fixtures/runtime_matrix.ncl` row `content-addressed-provenance-closeout`; focused cargo rails for fingerprints, typed artifacts, transcripts, refactors, capabilities, remote preconditions, and schema/type discovery; archived Cairn change `.cairn/archive/2026-05-18-add-content-addressed-pipeline-provenance/` | Attach the focused closeout rail transcript, runtime-matrix checker output, OpenSpec validation output, and any provenance mismatch field name such as `schema.fingerprint`; do not infer remote execution or live connector discovery support from these pure contracts. |
| Native CLI subcommands other than the `seaglass-run` dogfood path | supported | `scripts/check-dogfood-native-cli-subcommands.sh`; profile command: scripts/check-dogfood-readiness-profile.sh --profile native-cli-subcommands; not required by `default-local` | Attach the checker transcript, exact command args, generated template/converted files, and stderr/stdout split for stdio conversion; reduce to `seaglass-run` default-local when isolating dogfood blockers. |
| Native daemon, MCP/native bridge, and agent-session RPC local lifecycle | supported | `scripts/check-dogfood-native-rpc.sh`; profile command: scripts/check-dogfood-readiness-profile.sh --profile native-rpc; not required by `default-local` | Attach the checker transcript, daemon endpoint log, MCP request/response transcript, malformed-request rejection output, and shutdown context; reduce to default-local headless checks when isolating non-RPC dogfood blockers. |
| Broad P2P/relay networking deployment surfaces | supported | `docs/dogfood-p2p-networking-readiness.md`; `docs/dogfood-p2p-networking-readiness.json`; `scripts/check-dogfood-p2p-networking-harness.sh` over captured evidence; capture command: `scripts/capture-dogfood-p2p-networking.sh`; profile command: `scripts/check-dogfood-readiness-profile.sh` with `--profile p2p-networking`; bounded target `local-iroh-two-peer-agent-rpc-no-relay`; not required by `default-local` | Attach `p2p-summary.json`, `p2p-transcript.json`, `p2p-harness.log`, peer identities, direct/no-relay mode, and failure phase for negative cases. The `p2p-networking` profile is supported only for the bounded local two-peer iroh agent-RPC no-relay target; unlisted relay/NAT traversal/distributed modes remain unsupported. |
| Public production deployment/SLA/customer release | unsupported | `docs/dogfood-release-readiness.md`; `docs/dogfood-public-production-readiness.md`; `docs/dogfood-public-production-readiness.json`; `docs/dogfood-public-production-receipt.schema.json`; `docs/fixtures/public-production/complete-receipts.json`; `public-production` profile remains `unsupported-fail-closed` | Do not infer public production readiness from a green dogfood rail; use the checklist and receipt schema as blocker evidence only until a separate production OpenSpec supplies SLA/support, deployment, security/privacy, observability, backup/restore, rollback, capacity, and customer-release evidence. |
<!-- dogfood-support-matrix:end -->

## Operator runbook

### Promote an internal dogfood revision

1. Start from a clean worktree.
2. Run:

   ```bash
   scripts/dogfood-release-readiness.sh
   ```

3. Save the generated report path from `target/dogfood-release-readiness/` with the revision being handed to dogfood users.
4. Cite this support matrix and any explicit preview/experimental/unsupported caveats in the handoff.

Use `--allow-dirty` only for candidate/debug runs. A promotion handoff should cite a clean committed revision.

### Headless failure handoff

Ask the reporter to attach:

- exact `seaglass-run` command and revision;
- pipeline file, input fixture, and output path requested;
- `--report-json` output;
- `--audit-receipt` output if available;
- generated output or partial-output context;
- whether cache was enabled, plus `--cache-dir` if used;
- rerun result with cache disabled or a fresh cache directory.

Rollback/recovery: rerun the last known-good revision or disable cache/skip-unchanged for one run. Do not reuse partially written outputs as evidence unless the report JSON marks the output handoff as available.

### Browser failure handoff

Ask the reporter to attach:

- browser/OS/WASM context and Seaglass revision;
- screenshot or harness artifact;
- DOM/log/console output if available;
- fixture id and dogfood workflow step;
- localStorage/profile reset result if persistence is suspected.

Rollback/recovery: reload in a clean browser profile/localStorage state or fall back to the supported headless `seaglass-run` path for the shared fixture.

### Evidence rule for new support claims

A row labeled **supported** must cite at least one executable gate, archived evidence directory, or operator guide in the Evidence column. New supported rows must also include failure/rollback handoff text. Run `scripts/check-dogfood-supported-surface.sh` before changing this page.

### Promotion profiles

Promotion profiles are machine-checkable in [dogfood-readiness-profiles.json](dogfood-readiness-profiles.json) and validated by:

```bash
scripts/check-dogfood-readiness-profile.sh --profile default-local
```

The `default-local` profile is the only supported profile required by the current dogfood rail. `file-format-matrix`, `cache-regression`, `native-cli-subcommands`, `browser-visual-editor`, bounded local `native-rpc`, `vm-app-matrix`, `browser-matrix`, `p2p-networking`, and `optional-expensive` are separately promotion-gated. `vm-app-matrix` is NixOS VM boot and served-app HTTP only (`nixos-app-http-smoke`); `browser-matrix` is one OMP desktop target (`desktop-omp-1280x800`), not Firefox, WebKit, mobile, or cross-browser certification. `optional-expensive` requires fresh evidence for both VM app and OMP browser gates. `public-production` remains `unsupported-fail-closed`.
