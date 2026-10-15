# Real-world validation corpus

This opt-in corpus uses two pinned upstream sources. Dataset bytes stay in
`target/benchmark-data/validation-corpus/`.

- `Arimancy/bts-flights-weather` at revision
  `e5b5183cadf0c11ffd4b4d05215c62fd7a43d92c` supplies two 64-row Parquet
  slices from the 2020 partition.
- `gunnarmorling/1brc` at revision
  `db064194be375edc02d6dbcd21268ad40f7e2869` supplies an operator-fetched
  10,000-row unique-key measurement source; its rows are not distributed here.

`manifest.ncl` records source revisions, source URLs, licenses, selected
columns, row bounds, derivation rules, byte sizes, and domain-separated BLAKE3
identities. `docs/contracts/benchmark_validation_corpus.ncl` validates its
shape before the fetch shell performs network or file effects.

## Fetch and verification

```sh
env CARGO_TARGET_DIR=target RUSTC_WRAPPER= \
  cargo run -q -p seaglass-script-tools --bin fetch-validation-corpus

env CARGO_TARGET_DIR=target RUSTC_WRAPPER= \
  cargo run -q -p seaglass-script-tools --bin fetch-validation-corpus -- --verify-only
```

The shell refuses missing files in `--verify-only` mode. It also rejects an
unsafe manifest path, an unknown source reference, a byte-size mismatch, or a
BLAKE3 identity mismatch.

## Reviewed validation bounds

The defects slice has these stable counts:

| Rule family | Minimum | Maximum |
|---|---:|---:|
| Missing origin weather | 11 | 11 |
| Missing actual departure | 38 | 38 |
| Invalid carrier or airport code shape | 0 | 0 |
| Upstream time-identity violation | 16 | 16 |

The clean slice must report zero for every family. The invalid-code rule stays
in the rail even though this pinned slice has no invalid codes. This protects
the zero-false-positive contract and detects source or rule drift.

## Parsing edge contracts

Strict and lenient parsing, temperature boundaries, malformed-row diagnostics, and duplicate station handling are covered by ordinary Rust contract fixtures in `seaglass-data-io/tests/benchmark/validation/corpus.rs`. The public checkout does not distribute a standalone measurements sample.
