# Tiger Style Rollout Notes

## Default command surface

Seaglass follows Octet's canonical consumer path.

Preferred runner:

```bash
cargo octet check
```

Repo-local convenience wrapper:

```bash
./scripts/octet-check.sh
```

The wrapper stays thin. If `cargo-octet` is on `PATH`, it delegates to
`cargo octet check`. Otherwise, it uses
`nix run github:OnixResearch/octet/d87153a1bbfe4c3469b2dee6fb5512eafa812d88#cargo-octet -- check`. Set
`OCTET_PATH=/path/to/octet` to test a local checkout explicitly.

## Local pre-commit rail

The default local hook uses the repo-owned wrapper `scripts/hooks/octet-deny-all`.
Install it with:

```bash
nix develop -c pre-commit install
```

Replay it without committing with:

```bash
nix develop -c pre-commit run --all-files
```

`octet-deny-all` applies deterministic local-hook defaults (`RUSTC_WRAPPER=`,
`CARGO_BUILD_RUSTC_WRAPPER=`, `CARGO_INCREMENTAL=0`). It runs the policy guard
before the canonical launcher:

```bash
./scripts/check-octet-deny-all-policy.sh
./scripts/octet-check.sh
```

Use the policy guard when workspace metadata, Dylint levels, warning budgets,
finding baselines, or broad Tiger Style allowances are suspect:

```bash
./scripts/check-octet-deny-all-policy.sh
```

`./scripts/check-octet-precommit-rails.sh` can diagnose hook installation and
configuration, but neither static guard proves execution. Run
`./scripts/octet-check.sh` for the actual local two-set gate and build the
Nix Octet check independently; the executable pre-commit hook invokes the
local gate when triggered.

## Workspace-owned defaults

Workspace policy now lives in `Cargo.toml`:

```toml
[workspace.metadata.octet]
default_scope = ["--workspace"]
cargo_check_args = ["--all-targets", "--all-features"]
```

The no-argument wrapper runs two native sets: workspace/all-targets with
default features, then workspace/all-targets with all compatible features.

Override the scope explicitly when needed:

```bash
cargo octet check -p seaglass-types
cargo octet check --workspace --exclude seaglass-web -- --all-targets
```

The same arguments work through `./scripts/octet-check.sh`.

## Prerequisites

One of these must be true:

- `cargo-octet` is available on `PATH`.
- `nix` is available so the wrapper can run the reviewed immutable `github:OnixResearch/octet/d87153a1bbfe4c3469b2dee6fb5512eafa812d88#cargo-octet` source.
- `nix` is available and `OCTET_PATH` points at a local Octet checkout.

The repo-local wrapper does not own Dylint driver bootstrapping, lockfile
protection, or toolchain shims. Those functions live in upstream `cargo-octet`.
Seaglass does not need repo-local `cargo-dylint` or `dylint-link` instructions.

## Consumer-owned tuning

`dylint.toml` at the workspace root owns Seaglass-specific tuning. All 72 lints
from the reviewed catalog are set to `deny`. Their source revision and promotion
evidence are in `docs/octet-lint-rollout.ncl`. Seaglass sets
`module_file_count_max = 37` because the current toolchain reports the Rust
`core/src` directory. Remove this override when Octet filters that sysroot path
before `module_file_count` emits.

Example threshold override:

```toml
[octet]
function_length_max = 90
```

Each non-default value should include a rationale and a cleanup trigger in the
rollout notes or follow-up change.

## Pipeline ratchet guard

`seaglass-pipeline` has an incremental broad-allow guard:

```bash
scripts/check-pipeline-tigerstyle-ratchet.rs --self-test
scripts/check-pipeline-tigerstyle-ratchet.rs --root .
```

The guard allows the existing crate-level rollout baseline in
`seaglass-pipeline/src/lib.rs`, accepts scoped compile-safe
`cfg_attr(..., allow(tigerstyle::..., reason = ...))` items, and rejects new
crate-level or file-wide Tiger Style allowances unless a nearby
`tigerstyle-ratchet-exception: r[...]` comment names an active Cairn owner.

Refresh the focused pipeline inventory with:

```bash
CARGO_INCREMENTAL=0 RUSTC_WRAPPER= ./scripts/octet-check.sh -p seaglass-pipeline -- --lib
```

Classify local `seaglass-pipeline` findings separately from dependency noise before claiming cleanup progress. Save fresh operator transcripts with the exact revision and include a handoff note for remaining local findings. Historical private evidence directories are not distributed.

## Deferred targets

The old wrapper-era warning counts in archived OpenSpec evidence are no longer a
safe planning baseline after upstream's first-class runner and starter-profile
promotion work. Treat them as historical context only.

### Deferred packages

These packages still stay out of the no-argument path until Seaglass saves a
fresh first-class-runner inventory:

| package | reason | next step |
|---------|--------|-----------|
| `seaglass-types` | Polars transitive deps still need a fresh nightly-path spotcheck | re-check after next Polars patch or nightly bump |
| `seaglass-pipeline` | 2026-05-19 donor-root replay no longer surfaced pipeline findings; current replay is dominated by script-tool/CLI diagnostics | keep deferred until a clean donor-root replay exists after the remaining shell/script-tool debt |
| `seaglass-web` | 2026-05-19 focused replay is clean after archived `cleanup-web-tigerstyle-findings` | keep deferred until a separate scope-widening change intentionally promotes it |
| `seaglass-document` | 2026-04-17 final sweep replay is warning-free on the donor-root slice; no-argument scope stays unchanged until a separate widening change lands | promote in a follow-up scope-widening change when reviewers want it in the starter path |

### Deferred lint-family cleanup

Use targeted `cargo octet check -p <crate>` runs to classify newly noisy or
recently promoted families before widening the default path again. Do not rely
on the earlier wrapper-era family counts when planning this next phase.

### Workspace-safe deferred-package spotchecks

For Polars-backed deferred crates, standalone `cargo check -p <crate> --all-targets`
and plain `cargo octet check -p <crate>` are not reliable. They can drop
workspace feature unification and re-trigger patched `polars-io`
`tokio::fs` / `block_in_place` failures before the target crate is checked.

Keep one `tokio/full` donor root in scope, exclude the rest of the workspace
roots, and limit the replay to `--lib --bins`. Current donor: `seaglass-cli`.
If that crate stops carrying `tokio/full`, pick another donor root and update
this note.

The pipeline donor-root replay is now declared in `docs/polars-feature-donor-rails.ncl` and rendered with `scripts/check-polars-feature-donor-rails.sh --dry-run-command`. Update that metadata before changing the selected package set, donor roots, target assumptions, or failure classifications.

```bash
# 2026-04-16 seaglass-document replay
cargo check --workspace -p seaglass-document -p seaglass-cli \
  --exclude tiered-cache \
  --exclude seaglass-constants \
  --exclude seaglass-types \
  --exclude seaglass-transformations \
  --exclude seaglass-fileio \
  --exclude seaglass-mapping \
  --exclude seaglass-web \
  --exclude seaglass-ui \
  --exclude seaglass-sql \
  --exclude seaglass-pipeline \
  --exclude seaglass-viewmodel \
  --exclude seaglass-platform \
  --exclude seaglass-validation \
  --exclude seaglass-nickel \
  --exclude seaglass-dataframe-display-adapter \
  --exclude seaglass-test-harness \
  --exclude h3-iroh \
  --exclude seaglass-daemon \
  --exclude seaglass-h3-proxy \
  --lib --bins

./scripts/octet-check.sh --workspace -p seaglass-document -p seaglass-cli \
  --exclude tiered-cache \
  --exclude seaglass-constants \
  --exclude seaglass-types \
  --exclude seaglass-transformations \
  --exclude seaglass-fileio \
  --exclude seaglass-mapping \
  --exclude seaglass-web \
  --exclude seaglass-ui \
  --exclude seaglass-sql \
  --exclude seaglass-pipeline \
  --exclude seaglass-viewmodel \
  --exclude seaglass-platform \
  --exclude seaglass-validation \
  --exclude seaglass-nickel \
  --exclude seaglass-dataframe-display-adapter \
  --exclude seaglass-test-harness \
  --exclude h3-iroh \
  --exclude seaglass-daemon \
  --exclude seaglass-h3-proxy \
  -- --lib --bins

# 2026-04-17 seaglass-pipeline replay
cargo check --workspace -p seaglass-pipeline -p seaglass-cli \
  --exclude tiered-cache \
  --exclude seaglass-constants \
  --exclude seaglass-types \
  --exclude seaglass-transformations \
  --exclude seaglass-fileio \
  --exclude seaglass-mapping \
  --exclude seaglass-web \
  --exclude seaglass-ui \
  --exclude seaglass-sql \
  --exclude seaglass-document \
  --exclude seaglass-viewmodel \
  --exclude seaglass-platform \
  --exclude seaglass-validation \
  --exclude seaglass-nickel \
  --exclude seaglass-dataframe-display-adapter \
  --exclude seaglass-test-harness \
  --exclude h3-iroh \
  --exclude seaglass-daemon \
  --exclude seaglass-h3-proxy \
  --lib --bins

./scripts/octet-check.sh --workspace -p seaglass-pipeline -p seaglass-cli \
  --exclude tiered-cache \
  --exclude seaglass-constants \
  --exclude seaglass-types \
  --exclude seaglass-transformations \
  --exclude seaglass-fileio \
  --exclude seaglass-mapping \
  --exclude seaglass-web \
  --exclude seaglass-ui \
  --exclude seaglass-sql \
  --exclude seaglass-document \
  --exclude seaglass-viewmodel \
  --exclude seaglass-platform \
  --exclude seaglass-validation \
  --exclude seaglass-nickel \
  --exclude seaglass-dataframe-display-adapter \
  --exclude seaglass-test-harness \
  --exclude h3-iroh \
  --exclude seaglass-daemon \
  --exclude seaglass-h3-proxy \
  -- --lib --bins
```

## Evidence freshness

Historical rollout inventories and private collaboration transcripts are not distributed and do not certify the current checkout. Collect fresh package-scoped findings before choosing cleanup work or widening scope. Keep lint levels unchanged while fixing owned findings; classify Rust sysroot, Cargo registry/checkouts, patched dependencies, and vendored code separately from first-party source. A lint pass is not runtime proof.

## Widening criteria

Promote a deferred package or family into the default path when:

1. a spotcheck shows bounded, reviewable findings
2. saved evidence exists in a follow-up OpenSpec or equivalent reviewable note
3. any needed `dylint.toml` overrides are documented with cleanup triggers
4. the widened path still uses explicit scope in workspace metadata instead of
   reviewer memory

## Current migration state

Seaglass uses the first-class `cargo-octet` command surface. The flake runs
both native workspace/all-target feature sets through `octet.lib.mkConsumerCheck`.

Use `./scripts/octet-check.sh` for the canonical two-set local gate. Use
`./scripts/check-octet-deny-all-policy.sh` to detect policy reduction. Use
`nix build .#checks.$(nix eval --impure --raw --expr builtins.currentSystem).octet`
for the equivalent Nix aggregate.

A pass proves zero first-party findings for the documented native sets. It does
not prove runtime behavior, unsupported target combinations, or external code.
