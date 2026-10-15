# seaglass-nickel

`seaglass-nickel` is the compatibility facade for Seaglass Nickel support.
Existing `seaglass_nickel::*` imports remain valid during migration, but new
code should prefer the narrow crates below.

## Narrow import paths

- Use `seaglass-nickel-eval` (`seaglass_nickel_eval`) for generic Nickel
  evaluation, JSON export, import-path handling, Nickel errors, and Rust value
  to Nickel source serialization.
- Use `seaglass-config-nickel` (`seaglass_config_nickel`) for Seaglass-specific
  contracts, bundled stdlib imports, typed pipeline/mapping/keybinding/theme
  evaluators, app config, templates, stdlib serialization, and optional
  registry-backed dynamic contract validation.
- Use `seaglass-nickel-codegen` for the canonical `seaglass-codegen`
  implementation, codegen engine library, and golden fixtures for generated
  constants/theme output.
- Use `seaglass-nickel` only when preserving legacy imports or migrating callers
  that still need the facade. Its compatibility `seaglass-codegen-compat`
  entrypoint is a thin wrapper around `seaglass-nickel-codegen`.

The facade re-exports the narrow crates, so old imports continue to compile while
new call sites move to the crate that owns the behavior they use.

## Contract ownership

`seaglass-config-nickel/src/contracts/` is the canonical editable source for
hand-authored Seaglass Nickel contracts. Edit those files only; do not recreate
`seaglass-nickel/src/contracts/*.ncl` facade mirrors.

`seaglass_nickel::contracts::*` delegates to `seaglass_config_nickel::contracts::*`
so legacy imports stay stable without a second editable source tree. After a
contract edit, run:

```bash
CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo test -p seaglass-nickel --test contract_ownership
```

That guard proves facade-visible contract constants derive from the config crate
and fails if stale manual facade artifacts return.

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
