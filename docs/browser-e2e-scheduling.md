# Browser E2E scheduling metadata

Goal: generate advisory browser E2E groups from explicit or derived isolation facts without weakening the existing ignored browser rails.

Run the metadata/report check with:

```bash
scripts/check-browser-e2e-scheduling.sh --report
```

Generate the inventory model with:

```bash
scripts/check-browser-e2e-scheduling.sh --inventory
```

Dry-run the runnable schedule without launching an app or browser:

```bash
scripts/run-scheduled-browser-ui-rail.sh --dry-run
```

To execute the scheduled groups, keep OMP JavaScript Eval active for the entire child run:

```javascript
%load ./scripts/omp-browser-bridge.js
await runOmpBrowserRail({ command: ['./scripts/run-scheduled-browser-ui-rail.sh', '--execute'] })
```

The scheduled runner checks `http://127.0.0.1:${SEAGLASS_OMP_BROWSER_PORT:-8234}/v1/tabs` before app startup, fails if the bridge is unavailable, then runs group nextest commands with `--build-jobs 1`. It stops the app after the groups. `--include-live` is an explicit separate connector opt-in; default scheduling excludes live connector prerequisites. Dry-run reports are advisory, not browser execution evidence.

## Scope

This rail is advisory. It does not make any browser E2E group default-local, does not replace the full ignored browser harness, and does not parallelize visual or live tests by default.

## Scheduling facts

The checker derives facts from ignored `seaglass-test-harness` browser tests:

- shared-session read-only tests may be grouped as advisory parallel candidates;
- fresh-tab tests that avoid storage, visual, file-picker, live, and browser-global facts may be grouped as advisory parallel candidates;
- storage mutation, app reset, visual baseline, file-picker, live/default-off, and browser-global input facts remain serial with a rendered rationale;
- missing or unsafe metadata fails closed before a schedule is reported.

## Evidence handoff

Attach the generated inventory, scheduling report, positive/negative scheduler fixture output, and `cairn validate --root .` output when changing this policy.
