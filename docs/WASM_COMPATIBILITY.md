# WASM Compatibility Checks

Seaglass supports `wasm32-unknown-unknown` for the shared and browser-facing crates that participate in the web application and reusable runtime layers. The repository also contains native/server/test harness packages, so a full workspace WASM check is not expected to pass.

## Supported WASM check

Run the supported-crate gate from the repository root:

```bash
nix develop -c bash -lc './scripts/check-supported-wasm.sh'
```

The script runs `cargo check -p <package> --target wasm32-unknown-unknown` for the packages whose public contract includes WASM compilation. It sets `CARGO_TARGET_DIR=$PWD/target` by default and clears an ambient `RUSTC_WRAPPER` unless the caller explicitly provides one.

Add a package to `WASM_SUPPORTED_PACKAGES` in `seaglass-script-tools/src/supported_wasm.rs` when browser/shared code starts depending on its WASM contract; `scripts/check-supported-wasm.sh` remains the compatibility entrypoint.

## Agent-session embedding path

Agent-controlled UI sessions use a WASM-compatible protocol crate (`seaglass-agent-session`) plus browser/viewmodel adapters. The supported browser embedding path is:

1. keep the protocol, observation snapshots, trust policy, and patch metadata in WASM-safe crates;
2. run the planner/service host outside the browser first, reaching the UI through the agent-session/MCP bridge and viewmodel command APIs;
3. treat a full in-browser LLM provider as a future optional backend, not the default product control plane.

This keeps the web app deterministic and small while still allowing browser-hosted panels and tests to observe the same session state. DOM/browser automation remains a verification fallback; product control should go through the agent-session API and viewmodel command history.

For MCP/native bridge work, pair the supported WASM check with native package checks such as:

```bash
nix develop -c bash -lc 'cargo test -p seaglass-agent-session mcp && cargo clippy -p seaglass-agent-session --all-targets -- -D warnings'
```

## Native-only exclusions

Do not use this as a workspace-wide replacement for native checks. These packages are intentionally excluded from the supported WASM gate:

- `seaglass-cli`
- `seaglass-daemon`
- `seaglass-h3-proxy`
- `seaglass-transform-registry`
- `seaglass-test-harness`
- `h3-iroh`

The CLI, daemon, proxy, transform registry, and harness depend on native networking, process, connector, or test infrastructure. A full workspace command such as:

```bash
cargo check --workspace --target wasm32-unknown-unknown
```

can fail through dependencies such as Tokio/Mio even when the supported browser/shared crates are healthy. Treat those failures as native-only boundary work unless a feature explicitly needs browser WASM support.

## Related checks

For time API safety in WASM-compiled crates, also run the Rust-backed compatibility entrypoint:

```bash
nix develop -c bash -lc './scripts/check_wasm_time.sh'
```

The scoped crate list and detection rules live in `seaglass-script-tools/src/wasm_time.rs`.

For optimized web bundles, see [WASM Optimization Guide](./WASM_OPTIMIZATION.md).
