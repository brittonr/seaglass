# seaglass-nickel

This package owns the Nickel fixture and integration test rails. It no longer
exports a compatibility library or codegen wrapper. The mandatory example
contract rail remains:

```bash
cargo nextest run -p seaglass-nickel --test fixture_contracts all_example_pipeline_fixtures_pass_contract
```

Use `seaglass-config-nickel` (`seaglass_config_nickel`) directly for Seaglass
contracts, bundled stdlib, typed pipeline/mapping/keybinding/theme evaluation,
app config, templates, stdlib serialization, and registry-backed validation.
Use `seaglass-nickel-eval` (`seaglass_nickel_eval`) for generic Nickel evaluation,
errors, and Rust-to-Nickel serialization. `seaglass-nickel-codegen` owns the
`seaglass-codegen` binary and generated constants/theme golden fixtures.

## Styled Pipeline and Mapping Serialization

`seaglass_config_nickel::{pipeline_to_nickel_with_stdlib,
mapping_to_nickel_with_stdlib}` preserve authored JSON values. The serializer
emits `P.pipeline`, `P.csv_io`, `P.node`/`P.node_from`, or `T`/`M` helpers only
when their complete output matches the supplied record. Join `join_source`,
sparse indices, descriptions, disabled steps, extra parameters, non-default
CSV delimiters, and metadata stay in full Nickel records. Nullable fields
round-trip in raw records. Run `cargo test -p seaglass-nickel --test stdlib_serialize`
for consumer-visible serialization behavior.

Numeric pipeline helpers take Nickel numbers: `T.round "price" 0` accepts
integer decimal places from 0 through 10; `T.add "price" 10` and
`T.multiply "price" 2` accept numeric operands, not quoted strings. The helpers
encode their runtime parameters as strings (`decimals` for Round,
`value` for arithmetic). Mapping `M.round` uses the same `decimals` parameter.
Styled serialization preserves authored records rather than substituting a
helper when its parameter shape or numeric domain differs.
`M.substring` and `M.add_days` accept signed integer start/day offsets;
`M.substring` length and `M.split` index require non-negative integers.

For row operations, `T.filter "age >= 18"` takes only a SQL predicate, while
`T.aggregate groups specs` takes grouping columns and aggregation
specifications. Neither accepts a redundant column argument; both select the
`_row` row-operation column.

`T.sql_query "SELECT name, age FROM input WHERE age > 25"` likewise operates
on the entire input table and takes a single SQL string; the executor ignores
the transformation's column for SQL query execution.

## Contract ownership

`seaglass-config-nickel/src/contracts/` is the canonical editable source for
hand-authored Seaglass Nickel contracts. All fixture tests in this package use
the canonical owner imports directly; there are no facade contract mirrors.

The package's test-only `registry-contracts` feature forwards to the
`registry-contracts` feature of `seaglass-config-nickel` for registry fixture tests;
production callers enable that feature on `seaglass-config-nickel` directly.

## Nickel diagnostics

`NickelError::diagnostic()` returns a stable, redacted summary for logs, tests,
and Cairn evidence. Prefer summary fields over snapshotting full upstream Nickel
messages:

- `category` distinguishes evaluation, contract, deserialization, stdlib,
  template, serialization, and I/O failures.
- `mode`, `contract_family`, `type_name`, `source_label`, and `field_context`
  identify the selected Seaglass evaluator boundary such as `PipelineStrict` or
  `PipelineCompatibilityImport`.
- `safe_message` redacts secret-like values, DSNs, tokens, endpoints, request or
  response bodies, headers, cookies, and customer identifiers before evidence or
  logs store the summary.
- `remediation` is safe to show to users and points them back to the relevant
  contract/source label instead of echoing raw source text.
