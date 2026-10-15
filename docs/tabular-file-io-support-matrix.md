# Tabular file I/O support matrix

This matrix describes Seaglass tabular file **source/sink** support for internal dogfooding. It separates extension detection from executable file I/O support: recognizing a filename is not the same as being able to read or write that artifact.

## Status labels

- **supported** — implemented through the runtime/file-I/O source or sink boundary and covered by executable tests or gates.
- **detection-only** — the extension is recognized for routing or user feedback, but the source/sink operation is not implemented.
- **unsupported** — rejected with a structured unsupported-format error before file side effects.
- **not product pipeline I/O** — recognized elsewhere or semantically different, but outside the CSV/Parquet/Excel/JSON/generated XML tabular source/sink matrix.

## Native runtime/file-I/O matrix

| Format | Extensions | Detection | Source/read state | Sink/write state | Notes |
| --- | --- | --- | --- | --- | --- |
| CSV | `.csv` | detected | supported | supported | Default dogfood headless path and runtime matrix fixture format. |
| Parquet | `.parquet` | detected | supported | supported | Native-only tabular file source/sink support; WASM path-based file I/O remains unsupported. |
| JSON | `.json`, `.jsonl`, `.ndjson` | detected | supported | supported | Native bounded tabular JSON array and NDJSON/JSON Lines source/sink support. Streaming execution loads through the shared bounded parser and chunk iterator; WASM path-based file I/O remains unsupported. |
| Excel | `.xlsx`, `.xls` | detected | `.xlsx` supported native-only; `.xls` unsupported | `.xlsx` supported native-only; `.xls` unsupported | Bounded native `.xlsx` tabular source/sink support is promoted for internal dogfood. Legacy `.xls`, macro-enabled `.xlsm`, formulas, macros, styling, merged-cell fidelity, multi-sheet orchestration, browser/WASM path I/O, and remote Excel remain unsupported. |
| Generated XML | `.xml` | detected | supported for Seaglass-generated dataset shape | supported for Seaglass-generated dataset shape | XML source/sink support is limited to the Seaglass-generated `<dataset><data><row>...</row></data></dataset>` shape. Native streaming source and streaming sink execution are covered by the matrix for that generated shape. Arbitrary XML, schema inference, namespaces, mixed content, browser/WASM path I/O, and remote XML remain unsupported. |

## Explicit non-tabular boundaries

YAML and TOML are not product pipeline I/O formats for this matrix. JSON support is tabular JSON/NDJSON only, not arbitrary nested JSON. XML support is generated-shape dataset XML only, not arbitrary XML or external schemas.

## Evidence and checks

- Runtime matrix tests: `cargo test -p seaglass-pipeline --test pipeline_io_matrix`
- File-format dogfood gate: `scripts/check-dogfood-file-format-matrix.sh`

When updating support claims, update this matrix, the executable runtime matrix, and any dogfood support row in the same change.
