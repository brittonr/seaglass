# Seaglass

Seaglass is a Rust data-transformation application with a Dioxus browser editor,
a headless pipeline runner, and a Rust embedding facade. Pipelines combine
transformations, validation and tabular file I/O; Polars provides the dataframe
execution backend. Nickel (`.ncl`) is the primary authored pipeline format.

The runner emits JSON reports and audit receipts; the editor supports visual
pipeline editing and column type conversion. See the
[tabular I/O matrix](docs/tabular-file-io-support-matrix.md) for format/platform limits.

**Status:** source-checkout development and bounded internal dogfood use.
[Supported surfaces](docs/dogfood-supported-surface.md) have separate evidence
requirements; the Rust embedding surface is a dogfood preview. Source-public
release is **BLOCKED**, and public production remains independently
**unsupported-fail-closed**. No downloadable release, crates.io publication,
fresh-clone build guarantee or production SLA is claimed.

## Prerequisites

Obtain a checkout through an authorized [repository route](#repository-hosting).
Install Git and Nix with `nix-command` and `flakes` enabled. From the repository
root, enter the locked development environment before running Cargo or scripts:

```bash
nix develop --no-update-lock-file
```

The shell supplies Rust, Nextest, Nickel, Dioxus, Tailwind and pre-commit tooling.
Setup needs locked Nix/Cargo sources and Radicle seeds, and may bootstrap Python
property-testing tools through `uv`; this is not an offline setup procedure.

**Source access is currently a blocker.** Recorded anonymous checks fail for
pinned Rats (`76e915ae47947f24eef79045055c8f0b03102df6`), Kamacite, Octet, Cairn
and transitive `onix-artifact` sources.
See the [source-release evidence index](evidence/public-release/2026-10-14/index.json).
Commands below require satisfied prerequisites: they are not verified anonymous
onboarding, and populated developer caches do not prove fresh-checkout access.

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

The canonical repository is **private Radicle**, RID
`rad:z3xXXCQXCTquvAawh41YYs8yC8xmk`. GitHub `brittonr/seaglass` is a mirror,
not the canonical collaboration, CI or deployment route. See [hosting policy](docs/radicle-hosting.md);
these instructions authorize no visibility change, migration or publication.

**No examples or training data may be publicly distributed**, regardless of
license, sensitivity or synthetic origin. This includes top-level/crate-level
material and copies embedded in source, documentation, assets, generated output,
packages, binaries and publicly reachable Git history. Classify actual content;
production code, test fixtures and doctests are not automatically excluded by
filename. Existing local/private files and history remain retained.

**HOLD all public routes**—repository visibility changes, public Git pushes,
source archives, packages, binaries and app assets—until a separately authorized,
reviewed content- and history-safe route exists. Existing history contains
excluded material; deleting files, adding ignore rules or filtering an archive
does not clear reachable historical copies. See the
[release evidence index](evidence/public-release/2026-10-14/index.json).
Dependency access, security/advisory findings, an unresolved token-format fixture,
combined-distribution licensing and current build/test proof remain independent
blockers, separate from the [public-production boundary](docs/dogfood-public-production-readiness.md).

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
