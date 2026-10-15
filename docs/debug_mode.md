# Seaglass Debug Mode

## CLI diagnostics

Use the public `seaglass-cli` binary with a caller-owned Nickel pipeline and input file. No debug demonstration pipeline or sample input is distributed.

```bash
cargo run -p seaglass-cli --bin seaglass-cli -- \
  --pipeline pipeline.ncl --input input.csv --output output.csv --verbose

cargo run -p seaglass-cli --bin seaglass-cli -- \
  --pipeline pipeline.ncl --input input.csv --output output.csv --debug
```

`--verbose` (`-v`) selects debug-level console tracing rather than the default info level. `--debug` (`-d`) enables detailed execution diagnostics. These flags are accepted by the CLI; they are not commands to launch a bundled example.

## Build configuration

The CLI has an optional `cli-debug` compatibility feature forwarded to `seaglass-types`. It is distinct from selecting console tracing verbosity.

```bash
cargo build -p seaglass-cli --bin seaglass-cli
cargo build -p seaglass-cli --bin seaglass-cli --features cli-debug
```

The generated executable is `target/debug/seaglass-cli` (or `target/release/seaglass-cli` for `--release`). Do not use the retired `cli` binary name.

## Log files and filtering

`--log-file` enables console and file logging. In that mode, tracing filters use `RUST_LOG` when supplied; otherwise the file defaults to info and the console uses the selected verbosity.

```bash
RUST_LOG=debug cargo run -p seaglass-cli --bin seaglass-cli -- \
  --pipeline pipeline.ncl --input input.csv --output output.csv \
  --verbose --log-file target/debug-run.log
```

Console-only logging chooses its maximum level from `--verbose`. Setting `SEAGLASS_DEBUG` enables extra error-category/recoverability information on failure; it is not a replacement for the verbosity flag.

## Failure handoff

Keep the exact revision, command arguments, pipeline configuration, platform, relevant redacted logs, and structured error. For replayable execution evidence, also provide `--execution-timestamp` and `--audit-receipt`; see [Operator audit receipts](operator-audit-receipts.md). Avoid publishing raw rows, sensitive columns, credentials, or private absolute paths in diagnostic bundles.

## Web diagnostics

Browser/WASM tracing and native terminal tracing are separate surfaces. Browser console diagnostics do not prove terminal output. See [Dioxus logger terminal output](DIOXUS_LOGGER_TERMINAL_OUTPUT.md) for the boundary. This checkout does not claim an implemented web debug overlay or reserve a future keyboard shortcut as a supported feature.
