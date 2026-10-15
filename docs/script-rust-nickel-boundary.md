# Rust/Nickel script boundary

Seaglass repository automation is Rust/Nickel-owned.

## Policy

- Maintained automation entrypoints use Rust as the durable source of truth, normally through `seaglass-script-tools` bins.
- Structured configuration, fixtures, and generated policy inputs use Nickel where appropriate and are checked or exported by Rust-backed gates.
- Existing `.sh` or `.py` paths may remain only as compatibility launchers that delegate to an existing Rust/Nickel-backed implementation.
- Tracked `.sh`/`.py` files outside the inventory fail the `check-script-rust-migration` guard.
- Non-runtime exceptions must be explicit inventory entries with a bounded category. They do not count as maintained automation or readiness gates.

## Exception classes

Current allowed exception classes are intentionally narrow:

- `archived-note`: historical OpenSpec archive notes preserved as evidence/history, not live automation.
- `language-template`: product template material for a supported language surface, not repository automation.

Any new exception class must explain why the file is not maintained automation and why Rust/Nickel conversion is not the right owner.

## Verification

Run the migration guard from the repo root:

```bash
RUSTC_WRAPPER= CARGO_INCREMENTAL=0 cargo run --quiet -p seaglass-script-tools --bin check-script-rust-migration
```

During the active `enforce-rust-nickel-script-boundary` OpenSpec, this guard is expected to fail until every active root/example/hook helper is migrated, removed, or explicitly classified. The failure list is the drain backlog.
