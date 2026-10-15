# Column Type Management Plan

## Status

Column type management is partially implemented and covered by focused unit, web, parity, and OMP Eval-backed browser checks.

Implemented in:

- `0970fbe01 Add column type conversion support`
- `72e419179 Preview column type conversions`
- `d17c70923 Add column conversion dropdown contract`
- `37f06e727 Fix live ABP column conversion test`
- `23da43cb7 Add column conversion undo coverage`
- `54d739cc2 Guide type mismatch transformation errors`
- Current slice: pipeline type inference now covers the full explicit conversion family (`ToInt`, `ToFloat`, `ToString`, `ToBoolean`, `ToDate`, `ToDateTime`)

## Implemented

### Display column types

- `DataFrameDisplayService` maps Polars dtypes to stable UI labels:
  - `String` -> `Text`
  - integer dtypes -> `Integer`
  - `Float32` / `Float64` -> `Decimal`
  - `Date` -> `Date`
  - `Datetime(..)` -> `DateTime`
  - `Boolean` -> `Boolean`
  - `Duration` -> `Duration`
  - `Time` -> `Time`
  - `Binary` / `BinaryOffset` -> `Binary`
  - `List(..)` -> `List`
  - `Null` -> `Null`
  - fallback -> `Unknown`
- Table headers render type badges through the Dtables header path.
- Covered by `seaglass-dataframe-display-adapter` tests.

### Type conversion transformations

- Existing type conversion support is wired through the shared transformation system for UI type targets.
- `ToDateTime` is now first-class:
  - shared `TransformationType::ToDateTime`
  - Polars `ToDateTimeTransformation`
  - registry/factory support
  - output naming support
- UI labels map to transformation names through viewmodel conversion logic:
  - `Integer` -> `ToInt`
  - `Decimal` -> `ToFloat`
  - `Text` -> `ToString`
  - `Date` -> `ToDate`
  - `DateTime` -> `ToDateTime`
  - `Boolean` -> `ToBoolean`

### Conversion UI and preview

- The column type badge opens a conversion dropdown.
- The dropdown shows valid target types for the current column type.
- The menu computes a bounded preview over full column values before applying conversion.
- Invalid full-column conversions are disabled before mutation.
- Preview reports invalid sample values with 1-based row numbers, capped to a small fixed example limit.
- Empty/null-like values are ignored for preview validation.
- DateTime preview accepts date-only `%Y-%m-%d`, `%Y-%m-%d %H:%M:%S`, and RFC3339-style strings.
- Date and DateTime dropdown options expose parse-format inputs with default placeholders (`%Y-%m-%d` and `%Y-%m-%d %H:%M:%S`) and rerun the full-column preview against the entered format before applying.

### Browser/dogfood contract coverage

- Stable test IDs exist for type badge/menu/options/preview rows.
- Shared contract fixture: `dogfood_ui_column_conversion_contract(invalid_sample: &str)`, with the invalid input diagnostic supplied by the caller.
- Live ignored OMP browser coverage lives in `seaglass-test-harness/tests/testtableinteraction.rs` as `interaction_column_type_conversion_preview_contract`.
- Start `scripts/serve-app.sh --daemon` for the app and use OMP JavaScript Eval `%load ./scripts/omp-browser-bridge.js` with `await runOmpBrowserRail({ command: ['cargo', 'nextest', 'run', '-p', 'seaglass-test-harness', '-E', 'test(interaction_column_type_conversion_preview_contract)', '--run-ignored', 'all', '--build-jobs', '1'] })` for this focused browser check.

### Transformation error guidance

- Type-related transformation execution failures append a bounded recovery hint to use the column header type menu before rerunning the transformation.
- Guidance is added once for errors that look like type mismatches, invalid dtypes, casts, or unsupported dtype operations.
- Unrelated errors keep their original message.

### Pipeline conversion inference coverage

- Pipeline type inference treats the explicit conversion family (`ToInt`, `ToFloat`, `ToString`, `ToBoolean`, `ToDate`, `ToDateTime`) as source-type agnostic.
- Output type inference reports the converted downstream type for all six conversion targets.
- The auto-conversion factory can synthesize all inferred conversion targets, including boolean and datetime conversions.

### Dtype boundary behavior

- Fixed-width Polars `Array(..)` columns now render with an explicit `Array` badge rather than falling through to `Unknown`.
- Unsupported or structurally complex display labels (`List`, `Array`, `Struct`, `Categorical`, `Unknown`) fail closed in the conversion dropdown and expose no implicit `Text` conversion until a dedicated UX is specified.
- The current `Decimal` UI label still represents float-backed decimal display/conversion; Polars precision/scale decimal support remains a separate unsupported boundary.

## Verified checks

Recent focused checks used while landing the implementation:

```bash
CARGO_INCREMENTAL=0 cargo test -p seaglass-transform-polars datetime_registry_includes_type_conversions
CARGO_INCREMENTAL=0 cargo test -p seaglass-viewmodel --lib column_type_logic
CARGO_INCREMENTAL=0 cargo test -p seaglass-dataframe-display-adapter --test dataframe_display display_extract_table_data_page_zero
CARGO_INCREMENTAL=0 cargo check -p seaglass-web
CARGO_INCREMENTAL=0 cargo test -p seaglass-test-harness --test dogfood_ui_parity column_conversion -- --nocapture
CARGO_INCREMENTAL=0 cargo test -p seaglass-test-harness --test test_table_interaction interaction_column_type_conversion_preview_contract --no-run
CARGO_INCREMENTAL=0 cargo test -p seaglass-script-tools shell_var_parser --lib
CARGO_INCREMENTAL=0 cargo test -p seaglass-script-tools abp_ld_library_path --lib
CARGO_INCREMENTAL=0 cargo test -p seaglass-test-harness --test test_table_interaction interaction_column_type_conversion_preview_contract -- --ignored --nocapture
CARGO_INCREMENTAL=0 cargo test -p seaglass-test-harness --test test_undo_redo interaction_column_type_conversion_undo_redo_round_trip --no-run
CARGO_INCREMENTAL=0 cargo test -p seaglass-test-harness --test test_undo_redo interaction_column_type_conversion_undo_redo_round_trip -- --ignored --nocapture
CARGO_INCREMENTAL=0 cargo test -p seaglass-viewmodel --lib column_type_logic
RUSTC_WRAPPER= RUSTC_BOOTSTRAP=1 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=target cargo test -p seaglass-pipeline type_inference::tests --lib
RUSTC_WRAPPER= RUSTC_BOOTSTRAP=1 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=target cargo test -p seaglass-pipeline pipeline_bridge_executes --lib
RUSTC_WRAPPER= RUSTC_BOOTSTRAP=1 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=target cargo test -p seaglass-dataframe-display-adapter display_column_type_names_common_and_nested_dtypes --lib
RUSTC_WRAPPER= RUSTC_BOOTSTRAP=1 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=target cargo test -p seaglass-viewmodel structural_dtype_labels_do_not_offer_implicit_text_conversion --lib
```

## Remaining gaps

### Additional dtype categories

The current display mapping covers common text/numeric/date/datetime/boolean cases plus time, duration, binary, list, array, and null dtypes. Additional Polars dtypes such as categorical, struct, and decimal precision/scale still need explicit UX treatment before claiming comprehensive dtype support.

### Documentation/user guide

User-facing guide material now lives in [column-type-management.md](column-type-management.md), with examples, format-string notes, undo/redo behavior, and current dtype limitations.
