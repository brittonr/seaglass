# Excel export boundary

Excel `.xlsx` is promoted only as a **bounded native tabular file source/sink** for internal dogfood. Legacy `.xls` and broader Excel workbook fidelity remain unsupported.

## Current status

| Surface | Status | Notes |
| --- | --- | --- |
| Extension detection | detected | `.xlsx` and `.xls` are recognized so callers can route to explicit support or unsupported-capability errors. |
| Native runtime/file-I/O `.xlsx` source | supported | Native `.xlsx` workbook tabular reading is covered by the dogfood tabular source/sink matrix. |
| Native runtime/file-I/O `.xlsx` sink | supported | Native `.xlsx` workbook writing is covered by the dogfood tabular source/sink matrix. |
| Legacy `.xls` / `.xlsm` source or sink | unsupported | Legacy and macro-enabled Excel files fail closed; convert to `.xlsx`, CSV, or Parquet first. |
| Browser/WASM Excel source/sink | unsupported | Browser fallback-to-CSV behavior is not a supported dogfood Excel artifact claim. |
| Streaming Excel execution | unsupported | Explicit streaming requests for Excel sources fail closed; convert to CSV or Parquet first. |

See [`tabular-file-io-support-matrix.md`](tabular-file-io-support-matrix.md) for the authoritative dogfood source/sink matrix.

## Promotion requirements

Any broader Excel promotion still needs a separate Cairn change with fixtures, executable positive/negative tests, receipt evidence, and operator rollback instructions. Out of scope: formulas, macros, styling, merged-cell fidelity, multi-sheet orchestration, remote Excel, and public-production claims.
