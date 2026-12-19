# Dogfood UI parity smoke

The dogfood UI parity contract uses the shared Rust fixture model at
`test-support/seaglass-runtime-fixtures/src/lib.rs`. Its
`dogfood_ui_smoke_contract()` derives expected UI labels and supported workflow
steps from `basic_uppercase_fixture()`. Contract tests and the native/headless
fixture rail check these expectations; they do not observe a live browser.

## Supported workflow

The current internal dogfood UI workflow is checked as a journey matrix by `scripts/check-dogfood-ui-journey-matrix.sh`. The matrix covers:

1. open/import the shared dogfood fixture;
2. inspect validation status;
3. run the supported transform;
4. inspect transformed output;
5. capture browser evidence artifacts;
6. reload persisted state.

## Negative fail-closed semantics

`scripts/check-dogfood-ui-negative-fail-closed.sh` checks the shared negative UI contract from `dogfood_ui_negative_fail_closed_contract()`. The contract covers unsupported import, malformed pipeline import, invalid transform configuration, validation-prerequisite failure, empty-run blocking, and redacted failure receipts. Each negative row must expose deterministic visible error/status text, preserve pipeline state before mutation, and keep unsupported claims such as host-filesystem export out of the supported browser surface.

## Accessibility keyboard rail

`scripts/check-dogfood-ui-accessibility-keyboard.sh` checks the bounded accessibility/keyboard contract from `dogfood_ui_accessibility_keyboard_contract()`. The rail covers keyboard access for menus, command palette search/dismissal, dialogs/overlays, and primary workflow buttons. It requires deterministic selector/role/label markers and expected focus/recovery behavior, while explicitly keeping full WCAG certification, screen-reader vendor matrices, and mobile assistive-technology matrices out of scope.

## Persistence migration rail

`scripts/check-dogfood-ui-persistence-migration.sh` checks the bounded persistence/migration contract from `dogfood_ui_persistence_migration_contract()`. The rail covers exact reload restoration for nodes, edges, transforms, and output state, plus stale-payload migration and malformed saved-payload fail-closed behavior. It explicitly excludes cross-browser storage quota guarantees, cloud sync or multi-device persistence, and public-production data migration readiness.

## Bombadil property actions rail (separate operator run)

`scripts/run_bombadil.sh` runs the stateful Bombadil browser spec against a
serving `seaglass-web` app with Bombadil installed. It is not part of the
bundled parity smoke and is not proved by searching the TypeScript spec for
action/property names. Use it separately when its runtime prerequisites exist.

## Visual region regression rail

`scripts/check-ui-visual-region-regression.sh` verifies non-empty checked-in region baselines for the validation panel, data table, status bar, and transformation controls. `scripts/check-visual-regression-default-rail.sh` validates capture metadata inventory only. Neither runs screenshot assertions or verifies their source by string search. Browser-backed visual comparisons require a separate operator run of `scripts/visual_regression.sh` with its app/browser prerequisites.

## Supported parity semantics

The parity contract checks fixture identity, native observation, validation outcome, output column names/values, workflow steps, and explicit unsupported-surface boundaries. Host-filesystem export is excluded from browser support claims. Browser-visible output and captured artifacts require a separate operator-backed browser run; passing this fixture contract cannot establish them.

## Verification

```bash
scripts/check-dogfood-ui-journey-matrix.sh
scripts/check-dogfood-ui-negative-fail-closed.sh
scripts/check-dogfood-ui-accessibility-keyboard.sh
scripts/check-dogfood-ui-persistence-migration.sh
scripts/check-dogfood-ui-parity-smoke.sh
```

Current bundled audit receipt: `evidence/final/2026-05-13-ui-audit-current.txt`.

The journey, negative fail-closed, keyboard, and persistence gates execute
their shared-fixture UI contract tests. The broader parity smoke also checks
visual capture inventory and region baselines, failure-bundle behavior, and
the WASM shell harness. It does not search test or fixture source for function
names. Browser-backed visual and Bombadil runs remain separate operator rails;
passing this launcher is not evidence that they ran. The internal dogfood
rail also invokes this launcher through `scripts/dogfood-release-readiness.sh`.
