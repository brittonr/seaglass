# CI Gates

Seaglass's canonical CI entrypoint is the Radicle/Kiln route declared by
onix-core for `rad:z3xXXCQXCTquvAawh41YYs8yC8xmk`. The hosted Aspen
provider is configured to run `nix flake check --no-update-lock-file` on
the exact local Radicle commit, with the pinned Cairn artifact override.
This repository defines the `checks.x86_64-linux` set that command evaluates
and builds. The hosted route is declared, not proven active by this checkout:
no new push-to-status drill or live CI execution has been observed here.

Run `nix flake check --no-update-lock-file` locally to exercise the native
source, architecture, script-tools Rust tests, Nickel-generated Rust/CSS/theme
drift, Octet, Nix builds, VM checks, and the bounded unattended browser E2E
check. The `workspace-nextest` check
verifies the sealed 60-artifact TPC-H fixture, sets
`SEAGLASS_TPCH_REQUIRE=1`, and runs
`cargo nextest run --workspace -P ci --offline --build-jobs 4 --no-fail-fast --success-output immediate`
against a writable patched source tree and offline Cargo vendor directory,
with pinned Hegel 0.2.3 and Hypothesis 6.151.9. Focused Nix checks
`unit2nix-source-routing` and `unit2nix-git-source` cover the patched Cargo
source and independent clean-tree/Git-object pins.

The check uses `--no-fail-fast` to execute all selected tests while retaining
a nonzero exit status for any failure. `seaglass-connector-duckdb` enables
both `bundled` and `parquet` for its DuckDB dependency, compiling Parquet
support into the library instead of fetching it at runtime.

The fixture-required host test commands are:

```sh
SEAGLASS_TPCH_REQUIRE=1 TMPDIR=/home/brittonr/.cargo-target/tmp CARGO_BUILD_JOBS=2 RUSTC_WRAPPER= cargo test --offline --workspace -p seaglass-sql --test tpch_correctness -- --nocapture
SEAGLASS_TPCH_REQUIRE=1 TMPDIR=/home/brittonr/.cargo-target/tmp CARGO_BUILD_JOBS=2 RUSTC_WRAPPER= cargo test --offline --workspace -p seaglass-sql --test duckdb_differential -- --nocapture
```

The TPC printed sample is `348406.05`; the pinned HF q17 answer
`348406.02` remains for audit, not as the q17 oracle.

The Nix check builds the fixture from 52 SHA-256-pinned HF files at
revision `9c4692152388c198138a865af044a1b3e86e07db` and a SHA-256-pinned
`polars==1.32.0` wheel that converts eight upstream Parquet tables to snappy.
`docs/fixtures/tpch-scale1/hf-fetch-sha256.json` pins those source hashes,
the checked-in manifest hash, and the complete recursive fixed-output tree
hash `sha256-Xh/3xXaS2R42U8ktIdAyujNRBVY0UOUdYowMeGPlpnQ=`. A fresh
offline Nix store first needs these fixed-output inputs and any missing
browser/flake dependencies acquired online or from a trusted, signed binary
cache; only then can the full check and sandboxed Cargo run offline without
injecting a host fixture cache.

`checks.x86_64-linux.browser-e2e-default` runs inside the Nix sandbox: it
serves the built `dx-web-build` WASM app on loopback,
starts `scripts/nix-browser-bridge.py` backed by headless Firefox, and runs
the existing ignored interactions through
`cargo nextest run --offline -p seaglass-test-harness -P browser-e2e-default
--run-ignored only`. The check enforces the exact six selected identities,
first-pass outcomes, no nonempty browser-bridge error file, and an enforcing
zero-retry/zero-timeout/zero-panic budget. The named Nix
check is wired into `checks.x86_64-linux`, but a hosted browser run has not
been observed. It is not deployment/CD evidence.

`architecture-dependency-guard` runs both the strict zero-unallowlisted-edge
check and the selected-edge ratchet check in Nix; the local
`scripts/hooks/architecture-dependency-guard` invokes both modes in the
executable guard too. No command-token/source-text validator stands in for
either execution.

`output-path-authority` scans source in an executable Nix check.
`generated-constants` runs the actual Nickel generator and compares its Rust,
CSS and theme outputs with the repository versions in the Nix sandbox. The
other generated-artifact/proof-manifest and mutation-oracle rails in
`scripts/check-generated-artifacts.sh` are still local; a green flake check
does not claim they ran.

`crate-hashes.json` pins clean source trees,
while `git-object-hashes.json` independently pins deterministic, shallow Git
objects for Cargo's exact revisions. This includes the Dioxus components
commit `ccdb07f69383de008a0afadda0e5ab7ec14c1a9c` and the Radicle
`differential-execution-core` commit.

The Git-source check compares both fetched source
trees with their exact pinned commit trees through the vendor Git-object
path. The component-purity checker examines both production
`seaglass-ui/src/layout/zones.rs` and
`seaglass-ui/src/layout/zones/renderers.rs`; negative fixtures detect
forbidden zone translation in both files, production shell `js_sys::eval`,
and forbidden component backend imports/side effects.

Internal dogfood promotion uses `scripts/dogfood-release-readiness.sh`,
with generated evidence under `target/dogfood-release-readiness/`.

## Production deployment: unavailable

There is **no Seaglass application deployment or approved CD path** on
`britton-desktop`. It is the declared private Radicle replica and Kiln CI
host, not a Seaglass product host. The GitHub mirror has no Radicle
governance authority. Kiln CI does not approve a release, and a moved
`master`, status COB, or copied report must not trigger deployment.

Before any desktop CD implementation, a separately authorized operator must
establish and review **all** of these independent boundaries:

- Select the actual product surface to deploy (CLI, daemon, or web), its
  service owner, target topology, runtime dependencies, and persistent data
  policy. No desktop application service or microVM is assumed to exist.
- Authenticate the canonical private Radicle repository identity and signed
  `master` refs, and bind the candidate to one exact commit. Neither the
  GitHub mirror nor an untrusted command argument establishes source authority.
- Obtain the authoritative terminal successful Kiln CI run and report for
  that same RID and commit, with run identity and check scope, through an
  authorized report-access boundary. The current inventory has no
  privileged terminal report read; a status COB or copied report alone is
  insufficient.
- Obtain an independent, auditable production approval bound to the exact
  candidate. The implementer or deploy operator cannot approve their own
  change, and CI success cannot substitute for that approval.
- Review actual desktop host access and trust anchors, the application
  service definition and release artifact/source, exact Nix input and lock
  semantics if used, resource and secret boundaries, and who may activate
  or roll back a release. No host key, app service, or flake layout is
  supplied by this checkout.
- Define a host-owned check of the **running** revision and service health,
  durable deployment/recovery state, and tested failed-activation rollback
  and interruption reconciliation before allowing production mutations.

Until those facts and authorities exist, use only the documented CI and
operator test rails. Do not invent an approval, receipt, desktop service,
health probe, or fallback deployment command. No live deployment or host
service change is claimed here.

For legacy OpenSpec checkouts, the lifecycle check rejects a stale `openspec/changes/.drain-state.md` when it points at an archived or missing change. Use `scripts/test-openspec-lifecycle.sh` for focused fixture coverage of that failure mode.
