# seaglass-test-harness

Browser driver trait and E2E test harness for Seaglass.

## Architecture

```
BrowserDriver trait  ← port (pure interface)
    │
    ├── OmpDriver   ← adapter (reqwest → OMP Eval browser bridge)
    └── MockDriver   ← adapter (canned responses for unit testing)

WebTestHarness<D>    ← orchestrator (wait-for-ready, click-by-text, assertions)
SharedSession        ← OnceCell tab reuse for read-only tests
assertions           ← functional core (text matching, pixel diffing)
config               ← Nickel-based test configuration
```

## Running Tests

Unit tests (no browser needed):
```bash
cargo nextest run -p seaglass-test-harness
```

E2E tests require an active OMP JavaScript Eval bridge. The bounded shell runner below starts and stops the app at `http://localhost:8090` while its child rail runs; invoking the shell script without the bridge fails closed:

```javascript
%load ./scripts/omp-browser-bridge.js
await runOmpBrowserRail({ command: ['./scripts/run-browser-e2e-default-rail.sh'] })
```

For the full ignored browser suite or a focused direct `cargo nextest` child, the bridge does **not** start the app. Start it in a shell before invoking Eval, then stop it in a shell after the Eval run returns (even if a test fails):

```bash
./scripts/serve-app.sh --daemon
```

```javascript
%load ./scripts/omp-browser-bridge.js
await runOmpBrowserRail()
// Or, for a focused category while the app remains running:
await runOmpBrowserRail({ command: ['cargo', 'nextest', 'run', '-p', 'seaglass-test-harness', '-E', 'test(smoke_) & not(binary(postgres_live) | binary(s3_live) | binary(http_webhook_live))', '--run-ignored', 'all', '--build-jobs', '1', '--test-threads', '1'] })
```

```bash
./scripts/serve-app.sh --stop
```

The default bridge child excludes separate default-off `postgres_live`, `s3_live`, and `http_webhook_live` connector binaries. Run either the full or focused command above with the app running; do not rely on the earlier bounded shell runner, which stops the app on exit. For the scheduled app-managing rail, use `await runOmpBrowserRail({ command: ['./scripts/run-scheduled-browser-ui-rail.sh', '--execute'] })`; its `--dry-run` needs no browser. The bridge writes stdout/stderr under `target/e2e-all/omp-browser/` by default; set `artifactDir` for each run if logs must coexist.

## HTTP/webhook live integration

The harness owns a default-off live rail for HTTP/webhook evidence capture:

```bash
scripts/check-http-webhook-live-integration-harness.sh
```

Without `SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1`, the rail runs only receipt validation tests and skips live network execution. With host-owned HTTP/webhook policy variables set, it runs the ignored `live_http_webhook_smoke_emits_redacted_receipt` test, invokes `scripts/check-http-webhook-live-smoke.sh`, and validates that the receipt is hash-only and does not claim production support.

## Postgres and S3 live integration

The same default-off pattern covers Postgres and S3 promotion-evidence drains:

```bash
scripts/check-postgres-live-integration-harness.sh
scripts/check-postgres-nix-container-live-smoke.sh
scripts/check-s3-live-integration-harness.sh
```

Without `SEAGLASS_POSTGRES_LIVE_SMOKE=1`, `SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1`, `SEAGLASS_POSTGRES_NIX_CONTAINER_LIVE_SMOKE=1`, or `SEAGLASS_S3_LIVE_SMOKE=1`, these rails run only receipt validation tests or skip live network execution. With host-owned policy variables set, the ignored tests invoke the matching live-smoke script, validate the receipt file plus stdout, and fail closed on raw authority material or production-support claims. The Nix-container Postgres smoke is also default-off; when opted in with `SEAGLASS_POSTGRES_NIX_CONTAINER_LIVE_SMOKE=1` and `SEAGLASS_POSTGRES_NIX_CONTAINER_EVIDENCE_DIR=<dir>`, it builds a local Nix Docker Postgres service, runs both Postgres live-smoke adapters, and records non-promoting hash-only evidence.

## Test Naming Convention

- `smoke_*` — Read-only text/DOM assertions. Use `SharedSession` (shared tab, fast).
- `interaction_*` — Tests that click, type, or navigate. Own harness per test + `teardown()`.
- `visual_*` — Screenshot capture + pixel diff. Own harness per test + `teardown()`.
- `live_*` — Default-off host-owned live integration. Must be `#[ignore]` and fail closed without explicit opt-in.

## SharedSession

Read-only tests share a single browser tab via `SharedSession::get()`:

```rust
use seaglass_test_harness::session::SharedSession;

#[tokio::test]
#[ignore]
async fn smoke_page_has_data() {
    let s = SharedSession::get().await;
    s.assert_text_contains("customer_id").await.unwrap();
}
```

WASM boots once. All `smoke_*` tests in the same binary reuse that session.

## MockDriver

Unit-test harness logic without a browser:

```rust
use seaglass_test_harness::drivers::mock::MockDriver;

let driver = MockDriver::new()
    .with_text("50 rows, 8 cols")
    .with_js_result(r#"{"x":100,"y":200}"#);

let h = WebTestHarness::new(driver.clone(), config).await?;
h.click_by_text("button", "Save").await?;
assert_eq!(driver.clicks(), vec![(100, 200)]);
h.teardown().await?;
```

## Interaction Helpers

```rust
// By data-testid (stable, survives label changes)
harness.click_by_test_id("apply-button").await?;
harness.fill_input("search-box", "hello").await?;
harness.text_by_test_id("status-bar").await?;
harness.is_visible("apply-button").await?;

// By text content (use click_by_test_id when possible)
harness.click_by_text("button", "Save").await?;
```

## Waiting (not sleeping)

Use condition-based waits instead of `settle()`:

```rust
// Wait for text to appear
harness.wait_for_text("50 rows", Duration::from_secs(5)).await?;

// Wait for a CSS selector to match
harness.wait_for_selector(".data-table", Duration::from_secs(5)).await?;

// Wait for no panic indicators
harness.wait_for_no_panic(Duration::from_secs(2)).await?;

// Wait for text to disappear (loading spinners, modals closing)
harness.wait_for_text_absent("Loading...", Duration::from_secs(5)).await?;

// Wait for a CSS selector to stop matching
harness.wait_for_selector_absent(".spinner", Duration::from_secs(5)).await?;

// Wait for WASM boot (uses wait_for_selector internally)
harness.wait_for_ready().await?;
```

## data-testid Convention

Key UI elements have `data-testid` attributes for stable test selectors.

Dock tabs are auto-generated from panel IDs in `panel_header.rs` via
`format!("{}-tab", panel_id.replace('_', "-"))`. Menu buttons use `{menu_id}-menu`.

| Test ID | Element |
|---------|---------|
| `file-menu` | File menu bar button |
| `edit-menu` | Edit menu bar button |
| `apply-button` | Apply transformations button |
| `main-content-tab` | Data Table dock tab |
| `flow-view-tab` | Flow View dock tab |
| `nodes-panel-tab` | Nodes panel dock tab |
| `transformations-panel-tab` | Transformations dock tab |
| `validation-rules-panel-tab` | Validation Rules dock tab |
| `validation-results-panel-tab` | Validation Results dock tab |
| `nickel-preview-tab` | Nickel Source dock tab |
| `config-panel-tab` | Configuration dock tab |

Test IDs use kebab-case. Add new stable browser-test selectors to the typed registry in `seaglass-script-tools/src/testid/contract.rs`, then declare them in component RSX with `"data-testid": "my-id"`. Validate selector drift with `scripts/check-testid-contract-rail.sh`.

## Configuration

Defaults are compiled in. Override by creating `e2e_config.ncl` in the workspace `tests/` directory:

```nickel
{
  wasm_init_timeout_secs = 180,
  pixel_threshold = 50,
}
```

## Adding a New Driver

1. Create a driver module under `src/drivers/`
2. Implement `BrowserDriver` for your struct
3. Re-export from `src/drivers/mod.rs`
4. Tests use `WebTestHarness<MyDriver>` — no other changes needed
