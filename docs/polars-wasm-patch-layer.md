# Polars wasm patch layer

Seaglass pins the Polars Rust family at exact `0.55.2`. This is the Rust baseline used by Python Polars 2.0 release candidates.

Upstream Polars does not support `wasm32-unknown-unknown` as a complete target. Polars issue #22231 remains open. The upstream Pyodide workflow is disabled and removes streaming, cloud, async, Tokio, and decompression features before compilation.

## Vendor boundary

The root `[patch.crates-io]` table redirects eight crates:

- `polars-async`
- `polars-core`
- `polars-expr`
- `polars-io`
- `polars-lazy`
- `polars-mem-engine`
- `polars-plan`
- `polars-utils`

`polars-ops` uses the registry source. Upstream fixed the old Unicode nightly incompatibility, so Seaglass carries no local source delta for that crate.

## Owned patch mechanisms

The patch layer provides these bounded mechanisms:

- target-specific Tokio features and a current-thread wasm runtime;
- `web_time::Instant` for wasm timing paths;
- pure-Rust parquet compression features;
- no IPC compression edge to `zstd-sys` or `lz4-sys`;
- a target-only `getrandom/wasm_js` feature donor;
- typed mmap and missing-streaming errors instead of panics;
- an independent NDJSON Date feature gate;
- checked signed/unsigned integer literal folding in `polars-plan`: overflowing addition, subtraction and multiplication defer to execution instead of panicking before consumer-owned overflow guards run; floating-point folding is unchanged;
- exact `sha2 0.11.0-rc.5` in `polars-plan` so the Iroh 0.98 graph resolves.

These patches do not add Polars streaming-engine support. Seaglass does not enable that engine. The [Polars engine policy](polars-engine-policy.md) owns explicit in-memory collection and override rejection.

## Rebase evidence

The archived `polars-2-vendor-rebase` change contains:

- BLAKE3 identities for each pristine crate archive;
- exact unified diffs for the outgoing and incoming vendor trees;
- a complete changed-path classification;
- native and wasm32 compile transcripts;
- the feature-donor rail and its negative self-tests.

Do not copy old vendor trees onto a new Polars release. Download pristine sources, classify each old hunk, apply only the required mechanisms, and regenerate the incoming diff.

## Checks

Run the donor metadata and negative fixtures:

```bash
scripts/check-polars-feature-donor-rails.sh
scripts/check-polars-feature-donor-rails.sh --self-test
```

Compile the wasm dependency graph through a product consumer:

```bash
CARGO_INCREMENTAL=0 RUSTC_WRAPPER= \
  cargo check -p seaglass-data-io --target wasm32-unknown-unknown
```

A successful patched-crate compile does not prove application API parity or runtime wasm behavior. The strictness and engine Cairn changes own those claims.
