# Seaglass

Seaglass is a Rust data-transformation application with a Dioxus browser editor,
a headless pipeline runner, and a Rust embedding facade. Pipelines combine
transformations, validation and tabular file I/O; Polars provides the dataframe
execution backend. Nickel (`.ncl`) is the primary authored pipeline format.

The runner emits JSON reports and audit receipts; the editor supports visual
pipeline editing and column type conversion. See the
[tabular I/O matrix](docs/tabular-file-io-support-matrix.md) for format/platform limits.

**Status:** active public source repository (AGPL-3.0-or-later). First-party crates,
the headless `seaglass-run` / `seaglass-cli` runners, the `seaglass.process-port.v1`
out-of-process provider ABI, and the Rust embedding facade build directly from public
HTTPS sources with `--locked`. See [supported surfaces](docs/dogfood-supported-surface.md)
for surface maturity and [CI gates](docs/ci-gates.md) for verification scope.

## Prerequisites & `v0.1.0` Single-Binary Release Install

### Prebuilt `v0.1.0` Binaries (GitHub Releases)

Tagged releases (`.github/workflows/release.yml`) publish stripped standalone binaries (`seaglass-cli`, `seaglass-run`, and `seaglass-daemon`) for Linux (`x86_64-unknown-linux-gnu`) and macOS (`aarch64-apple-darwin`) with `SHA256SUMS` and `BLAKE3SUMS` checksum manifests and zero bundled examples or training data:

```bash
# Example: download and verify the v0.1.0 Linux x86_64 archive from GitHub Releases
VERSION=v0.1.0
ARCHIVE="seaglass-${VERSION}-x86_64-unknown-linux-gnu.tar.gz"
BASE="https://github.com/brittonr/seaglass/releases/download/${VERSION}"
curl -fsSLO "${BASE}/${ARCHIVE}"
curl -fsSLO "${BASE}/SHA256SUMS"
sha256sum --ignore-missing -c SHA256SUMS
tar -xzf "${ARCHIVE}"
./seaglass-cli --version
```

On Apple Silicon macOS, substitute `seaglass-${VERSION}-aarch64-apple-darwin.tar.gz` and verify with `shasum -a 256 -c SHA256SUMS`.

### Building from Source

Install Rust (stable, pinned in `rust-toolchain.toml`) and Git, or use Nix with
`nix-command` and `flakes` enabled (`nix develop --no-update-lock-file`):

```bash
cargo test --locked \
  -p seaglass-process-port-wire \
  -p seaglass-registry-model \
  -p seaglass-plugin-host \
  -p seaglass-runtime
```

All Cargo git dependencies resolve over anonymous public HTTPS (zero SSH keys required). Public GitHub Actions CI (`.github/workflows/ci.yml`) continuously verifies four jobs: `process-port-and-runtime`, `datalog-and-daemon`, `pipeline-and-cli`, and `ui-and-web-wasm` (including `wasm32-unknown-unknown` target checks).

## Out-of-Process Provider Ports (`seaglass.process-port.v1`)

Seaglass supports vendor-agnostic out-of-process providers over a strict, capability-attenuated
wire protocol (`seaglass-process-port-wire`, `#![forbid(unsafe_code)]`) with:

- **Single-shot & persistent NDJSON sessions** (`single_shot` | `persistent_ndjson`) with bounded crash auto-respawn, fail-closed circuit breaker, and concurrent read pools (`ProcessPortReadPool`).
- **Zero-copy data planes**: Parquet and Arrow IPC (`arrow_ipc`) over `0600` BLAKE3-verified files or Linux sealed `memfd_sealed` descriptors, plus chunked full-DAG streaming (`InvokeSourceNext`, `InvokeTransformBatch`, `InvokeSinkBatch`) with rolling BLAKE3 Merkle digests and planner projection pushdown.
- **Supply-chain & OS confinement**: TOCTOU-safe `executable_blake3` fd-verified binary pinning, Linux Landlock `read_only_handoff`, macOS Seatbelt SBPL parity, host-authorized auto-discovery (`--discover` / `GET /process-ports/discover`), zero-downtime hot-reload (`POST /process-ports/reload`), cell-pinned redacted diagnostics, and cross-boundary `AbiProvenanceEdge` lineage.

Inspect or attach host-authorized process ports from the CLI:

```bash
cargo run --locked -p seaglass-cli --bin seaglass-cli -- \
  process-ports --discover /path/to/authorized-ports --json
```

Validate any external process-port binary against the reference ABI conformance kit:

```bash
SEAGLASS_CONFORMANCE_PORT_BIN=/path/to/provider \
  cargo test --locked -p seaglass-plugin-host --test conformancekit
```

## CLI Explorer, Semantic Diff, Connectors & Bundle Compiler

`seaglass-cli` includes built-in commands for inspecting datasets, verifying drift, auditing connector capabilities, and packaging reproducible pipeline bundles:

- **Instant Terminal TUI (`tui`)**: zero-dependency Unicode/ANSI table explorer for CSV, TSV, Parquet, JSON/NDJSON, and Arrow IPC with live filtering, column profile stats overlay, cell-pinned diagnostic inspector, and deterministic non-interactive `--snapshot` rendering.
- **Semantic Table Diff (`diff`)**: delegates to `seaglass-runtime` to detect schema drift, row additions/removals/modifications, and per-column cell mutation counts, emitting BLAKE3-sealed `seaglass.table-diff.v1` receipts with raw cell values redacted by default (`--show-values` opt-in, `--fail-on-diff` exits with code 2 on drift).
- **Unified Connector Catalog (`connections`)**: reports the capability-checked matrix across all 7 built-in connectors (`local-file`, `duckdb`, `sqlite`, `postgres`, `mysql`, `s3`, `http-webhook`) alongside any host-authorized `--provider-port` or `--discover` external process ports.
- **Reproducible Pipeline Bundle Compiler (`compile`)**: compiles a Nickel pipeline into a deterministic, content-addressed directory (`pipeline.ncl`, `plan.canonical.json`, `manifest.json` sealed with `bundle_digest_b3`); `--verify` re-hashes every artifact and fails closed on any tamper, missing file, symlink, or path traversal.
- **3-Scope Signed P2P Share Tickets (`share`)**: mints, inspects, and revokes canonical BLAKE3-keyed-MAC `seaglass.p2p-share-ticket.v1` (`sgt1.<base64>`) tokens across `read-only-dashboard`, `interactive-filter`, and `collaborator-edit` scopes with expiry, local revocation registries, zero key-byte leakage, and fail-closed denial of unauthorized edits and `host-connector` reads.

```bash
# Instant terminal table explorer (interactive or deterministic --snapshot)
seaglass-cli tui data.parquet --filter region=US --max-rows 200 --snapshot

# Semantic table diff with redacted BLAKE3 receipt and CI drift gate
seaglass-cli diff baseline.csv candidate.csv --key id --receipt diff.receipt.json --fail-on-diff

# Unified built-in + external process-port connector catalog
seaglass-cli connections --json

# Compile and verify a reproducible BLAKE3-sealed pipeline bundle
seaglass-cli compile pipeline.ncl --out ./dist-bundle
seaglass-cli compile --verify ./dist-bundle --json

# Mint, inspect, and revoke 3-scope signed P2P share tickets
seaglass-cli share mint --scope interactive-filter --doc-id wb-1 --ttl-secs 3600 --key-file share.key --json
seaglass-cli share inspect "<TICKET>" --key-file share.key --action filter --json
seaglass-cli share revoke "<TICKET_ID>" --revocation-file revoked.json --json
```

## Reactive Charts, P2P Multiplayer, Out-of-Core Streaming, Lineage & AI Workbench

- **Reactive 6-Type Charts & Cross-Filtering (`seaglass-kernel`, `seaglass-daemon`, `seaglass-viewmodel`)**: deterministic aggregators for `Histogram`, `Bar`, `Line` (LTTB downsampling), `Scatter`, `BoxPlot` quantiles, and 2D `Heatmap` (`POST /charts/aggregate`) with Vega-Lite v5 export, bidirectional chart-brush <-> table cross-filtering, and brush-to-Nickel `Filter` promotion.
- **Automerge CRDT P2P Multiplayer & Ephemeral Presence (`seaglass-document`, `seaglass-daemon`, `seaglass-viewmodel`)**: byte-identical Automerge delta convergence (`seaglass.crdt-sync-batch.v1`, `POST /p2p/sync`) strictly isolated from ephemeral in-memory peer/agent presence cursors (`POST /p2p/presence`, `GET /p2p/presence`) and enforced by 3-scope signed share tickets (`POST /share/tickets`, `GET /share/tickets`, `POST /share/tickets/revoke`, `POST /share/verify`).

- **Out-of-Core Chunked Streaming (`seaglass-pipeline`)**: bounded-memory chunk planning (`StreamingMemoryBudget`, `OutOfCorePlan`, `OutOfCoreTelemetry`), Parquet-to-Parquet chunked streaming and spill-bounded `LazyFrame` execution with chunk-boundary-invariant rolling BLAKE3 integrity parity and explicit eager-operator fallback reporting.
- **Cell-Level Lineage & Datalog Contracts (`seaglass-runtime`, `seaglass-datalog-analysis`)**: unified native + out-of-process `LineageGraph` (`trace_column_origins`, `impacted_columns`) and positive-Datalog referential contract verification (`ForeignKey`, `Unique`, `NotNull`, `FunctionalDependency`, `AcyclicHierarchy`) with BLAKE3-sealed receipts.
- **Verifiable AI Data Workbench & Hybrid Daemon Offload (`seaglass-daemon`)**: zero-PII schema profiling (`POST /ai/profile`, MCP `seaglass_profile_schema`), deterministic Nickel pipeline synthesis validated fail-closed (`POST /ai/synthesize`, MCP `seaglass_synthesize_pipeline`), semantic diff (`POST /diff`, MCP `seaglass_diff_tables`), and bounded native Arrow IPC execution offload (`POST /offload/execute`).
- **Single-Binary Releases (GitHub Actions)**: tagged `v*` releases build stripped `seaglass-cli`, `seaglass-run`, and `seaglass-daemon` binaries for Linux (`x86_64`) and macOS (`aarch64`) with SHA-256 and BLAKE3 checksums and zero bundled examples or training data.

## Headless use

`seaglass-run` is the bounded batch entrypoint. Supply your own pipeline and input
files; no bundled example or training data is approved for public distribution.
For a CSV-input/CSV-output pipeline, run this from the repository root inside the
development shell, substituting your own absolute source paths:

```bash
manifest="$PWD/Cargo.toml"
pipeline=/absolute/path/to/your/pipeline.ncl
input=/absolute/path/to/your/input.csv
(
  cd "$(mktemp -d)" || exit
  cargo run --locked --manifest-path "$manifest" -p seaglass-cli --bin seaglass-run -- \
    --pipeline "$pipeline" --input "$input" --output result.csv \
    --report-json report.json && pwd
)
```

The printed directory contains the run's files. Native sink policy requires
relative output paths beneath the writable working directory: no absolute paths,
parent traversal or symlink escapes, and no replacement without `--overwrite`.
`--output` changes the destination, not the configured data format. Review your
pipeline's authored paths and side effects before execution.

A run refuses to publish more than 1,000,000 output rows and exits with code 4
unless `--max-output-rows <ROWS>` raises the limit. A numeric option value that
is not a whole number (`--max-output-rows abc`) exits with code 3 and runs
nothing, rather than running without the limit.

Use `--report-json -` for a report on stdout with human logs on stderr. To request
an audit receipt, add `--audit-receipt receipt.json` and
`--execution-timestamp "$timestamp"`, where `timestamp` is your explicit RFC3339
execution time (`2024-01-01T00:00:00Z`); a value that does not parse exits with
code 3 instead of falling back to the clock. A timestamp alone does not make
changing inputs replayable.
See [audit receipts](docs/operator-audit-receipts.md),
[cache/replay provenance](docs/cache-replay-provenance.md) and
[CLI output publication boundaries](docs/cli-output-publication.md).

The `seaglass-cli` binary retains compatibility commands and tuning controls,
including `validate` and `--dry-run`; they are not all runner flags. Inspect each
binary's `--help` rather than transferring flags between them.

## Browser development

From the repository root inside the development shell:

```bash
./scripts/serve-app.sh --daemon
# Open http://localhost:8090
./scripts/serve-app.sh --stop
```

This launches the local WASM editor, not a deployment. The editor and demo routes
are private/internal; public app assets are not approved for publication. Actual
interaction/visual evidence requires [browser rails](docs/full-test-harness.md),
not just a build or HTTP response.

## Building and checks

From the repository root inside the development shell, select the affected
surface rather than using an unqualified workspace build:

```bash
cargo build --locked -p seaglass-cli --bins
cargo check --locked -p seaglass-runtime
cargo test --locked -p seaglass-cli --test audit_receipt_acceptance
./scripts/check-full-test-harness-matrix.sh --metadata-only
```

The metadata command checks the harness inventory, not runtime behavior. For a
Nix CLI package, use `nix build .#cli --no-update-lock-file`. Supported WASM
compilation uses `./scripts/check-supported-wasm.sh`; a full-workspace WASM build
is not supported. See [WASM compatibility](docs/WASM_COMPATIBILITY.md).

The [full test owner map](docs/full-test-harness.md) defines focused and broad
rails; workspace tests do not cover all ignored, live-connector, browser or visual
suites. [CI gates](docs/ci-gates.md) and [internal release readiness](docs/dogfood-release-readiness.md)
define their own scope. Listed commands are not current build or CI success claims.

### Octet/Tiger Style pre-commit rail

Inside the development shell, install and replay the checked-in hooks:

```bash
pre-commit install
pre-commit run --all-files
```

The `octet-deny-all` hook runs the policy guard, then the workspace/all-target
Octet checks for default and all compatible features. The checked-in hook set
also includes architecture dependency and scoped fixture-execution gates; do
not skip or weaken them. Use `./scripts/check-octet-deny-all-policy.sh` and
`./scripts/check-octet-precommit-rails.sh` to check policy and hook drift.
These are local gates, not evidence of hosted CI or release approval.

## Repository map

| Area | Responsibility |
| --- | --- |
| `seaglass-cli`, `seaglass-web` | Native command-line and browser application shells |
| `seaglass-runtime` | Rust host facade for file/in-memory execution and preflight |
| `seaglass-kernel`, `seaglass-types` | Durable pipeline contracts and shared types |
| `seaglass-pipeline` | Pipeline planning, execution, caching and receipts |
| `seaglass-data-io`, `seaglass-pipeline-io` | Tabular data and pipeline serialization boundaries |
| `seaglass-viewmodel`, `seaglass-ui` | Editor state/commands and shared UI integration |
| `docs`, `scripts` | Owner guides and executable development/release rails |

Start with the [owner map](docs/full-test-harness.md) for the complete workspace.
Rust hosts should use the [embedding guide](docs/embedded-runtime.md), not CLI or
editor internals. A standalone host needs the checkout's transitive sources and
root Polars patches; a path dependency alone does not supply them.

## Repository hosting

Primary development is hosted on Radicle (`rad:z3xXXCQXCTquvAawh41YYs8yC8xmk`) with a
sanitized public source release mirrored at `github.com/brittonr/seaglass` (`main`).
See [hosting policy](docs/radicle-hosting.md).

**Public distribution policy:** Bundled examples, sample datasets, and training data
are excluded from public releases and archives. Supply your own pipeline `.ncl` and
input data files when running `seaglass-run`. See [public-production boundary](docs/dogfood-public-production-readiness.md).

## License

First-party Seaglass code is **AGPL-3.0-or-later** as of 2026-10-14, including the
SDK and `tiered-cache`. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE) for the
license, Onix Research attribution and scope. Earlier MIT grants and
`tiered-cache`'s earlier `MIT OR Apache-2.0` grants remain valid for earlier
covered copies; they are not a current whole-application dual-license option.
External dependencies, vendor/patch code and privately retained datasets keep
their own terms and notices; this change does not relicense them.

Conveying covered code/binaries requires applicable AGPL notice, license and
Corresponding Source compliance. For modified versions supporting remote network
interaction, section 13 requires prominently offering Corresponding Source to
remote users at no charge. Private use alone does not require public publication.
The license controls; this is not legal/distribution clearance or a hold exception.

For changes and review routing, see [CONTRIBUTING.md](CONTRIBUTING.md) and
[CHANGELOG.md](CHANGELOG.md). Report sensitive findings through
[SECURITY.md](SECURITY.md), not a public issue.
