# Seaglass

Seaglass is a Rust data-transformation application with a Dioxus browser editor,
a headless pipeline runner and a Rust embedding facade. Pipelines combine
transformations, validation and tabular file I/O using Polars. Nickel (`.ncl`)
is the primary authored pipeline format.

The public source repository is [brittonr/seaglass](https://github.com/brittonr/seaglass).
It is a source distribution, not a downloadable application or crates.io release.
Public-production support remains **unsupported-fail-closed**: publishing source
does not establish production readiness, an SLA, a security support matrix or
blanket legal/redistribution clearance.

## Prerequisites

Install Git and Nix with `nix-command` and `flakes` enabled. Obtain the public
checkout, then enter the locked development environment:

```bash
git clone https://github.com/brittonr/seaglass.git
cd seaglass
nix develop --no-update-lock-file
```

The environment supplies Rust, Nextest, Nickel, Dioxus, Tailwind and pre-commit
tooling. Setup also needs locked Nix/Cargo sources and Radicle dependencies, and
may bootstrap Python property-testing tools through `uv`; it is not offline.

**Anonymous onboarding is not verified.** Pinned Rats, Kamacite, Octet, Cairn and
transitive `onix-artifact` sources have recorded access failures. A local source
cache does not establish public availability of every pinned revision. Commands
below require access to those sources; no fresh-clone build guarantee is claimed.
Preserve lockfiles rather than substituting unreviewed revisions.

## Headless use

`seaglass-run` is the bounded batch entrypoint. Supply your own authored pipeline
and input files. For a pipeline configured with CSV input and output, run from
the checkout root inside the development environment, substituting your own
absolute source paths:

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

The printed directory contains the run's output. Native sink policy requires
relative output paths within the working directory: no absolute paths, parent
traversal or symlink escapes, and no replacement without explicit `--overwrite`.
`--output` changes the destination, not the pipeline's configured data format.
Review authored paths and pipeline side effects before execution.

Use `--report-json -` for JSON on stdout with human logs on stderr. An audit
receipt requires both `--audit-receipt receipt.json` and
`--execution-timestamp "$timestamp"`, with your explicit RFC3339 execution time.
An explicit timestamp alone does not make changing inputs replayable.

`seaglass-cli` retains compatibility commands and tuning controls, including
`validate`, `--dry-run` and `generate-data` for runtime data generation; they are
not all runner flags. Inspect each binary's `--help` rather than transferring
flags between them.

## Browser development

`seaglass-web` contains the Dioxus/WASM editor. Startup uses persisted state when
available; otherwise it initializes one unconfigured `Node 1`, not a bundled demo
pipeline.

No current built application, browser-interaction or visual proof is claimed for
this public cutover. Focused bootstrap checks do not substitute for browser
workflows. Browser development remains subject to the source/build prerequisites
above; no deployment or public app-asset release is approved by publishing source.

## Rust embedding

`seaglass-runtime` exposes file/in-memory execution and preflight request/result
APIs for host applications without importing CLI or editor internals. Embedding
is a local-checkout integration surface, not a published standalone crate.
A host's manifest must reproduce the checkout's root Polars patches and have
access to the transitive pinned sources; a path dependency alone supplies neither.

## Building and checks

Run scoped commands inside the development environment from the checkout root:

```bash
cargo build --locked -p seaglass-cli --bins
cargo check --locked -p seaglass-runtime
cargo test --locked -p seaglass-kernel --lib
```

Nix's CLI package is `nix build .#cli --no-update-lock-file`. WASM builds and
browser/live checks have separate prerequisites and scopes; an unqualified
workspace build is not an all-platform support check. Listing commands does not
claim a current successful build, test run or hosted CI result.

### Octet/Tiger Style pre-commit rail

Inside the development environment, install and replay checked-in hooks:

```bash
pre-commit install
pre-commit run --all-files
```

The `octet-deny-all` hook runs the policy guard, then workspace/all-target Octet
checks for default and all compatible features. The checked-in hook configuration
is authoritative; preserve its architecture and other applicable gates rather
than skipping or weakening them. Hook replay is local verification, not release
approval or hosted CI evidence.

## Repository map

| Area | Responsibility |
| --- | --- |
| `seaglass-cli`, `seaglass-web` | Native CLI and browser application shells |
| `seaglass-runtime` | Rust execution/preflight facade |
| `seaglass-kernel`, `seaglass-types` | Durable pipeline contracts and shared types |
| `seaglass-pipeline` | Planning, execution, caching and receipts |
| `seaglass-data-io`, `seaglass-pipeline-io` | Data and pipeline serialization |
| `seaglass-viewmodel`, `seaglass-ui` | Editor commands/state and UI integration |
| `scripts` | Development and verification launchers |

## Repository hosting

[GitHub](https://github.com/brittonr/seaglass) is the public repository for this
source distribution. The earlier private Radicle repository and
`seaglass-legacy` are legacy/private routes, not this public origin. Legacy
private history is not part of the reviewed public source route.

**No examples or training data may be publicly distributed**, regardless of
license, sensitivity or synthetic origin. This includes copies embedded in
source, documentation, assets, generated output, packages, binaries and reachable
Git history. Classify actual content rather than assuming a filename alone makes
production code or a test fixture safe or excluded. Local/private retention does
not authorize public redistribution.
The exclusion does not ban users from privately processing their own input or
generating runtime data.

Approval of this reviewed, history-safe source route does not approve other
archives, packages, binaries, app assets or legacy-history pushes. Additional
publication routes require their own content/history review and authorization.
Pinned-source access failures, known dependency advisories and production-security
limitations remain unresolved; this source review does not resolve them or
establish production readiness.

## License

First-party Seaglass code is **AGPL-3.0-or-later**, including the SDK and
`tiered-cache`. See [LICENSE](LICENSE) and [NOTICE](NOTICE) for the license,
Onix Research attribution and scope. Earlier MIT grants and `tiered-cache`'s
prior `MIT OR Apache-2.0` grants remain valid for covered earlier copies; they
are not a current whole-application dual-license option. External dependencies,
vendor/patch code and privately retained data keep their own terms and notices.

Conveying covered code/binaries requires applicable AGPL notice, license and
Corresponding Source compliance. For modified versions supporting remote network
interaction, section 13 requires prominently offering Corresponding Source to
remote users at no charge. Private use alone does not require public publication.
The license text controls; this summary is not distribution clearance.

See [CONTRIBUTING.md](CONTRIBUTING.md) for changes and review routing,
[CHANGELOG.md](CHANGELOG.md) for project changes, and [SECURITY.md](SECURITY.md)
for sensitive findings; do not report those publicly.
