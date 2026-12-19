# Dogfood browser matrix readiness

This checklist defines the bounded browser/device matrix currently supported for internal dogfood evidence. It is not public production, SLA, customer-release, mobile, tablet, Firefox, WebKit, or assistive-technology certification evidence.

## Current configured targets

- `desktop-omp-1280x800`
  - browser: `omp-browser`
  - device: `desktop`
  - viewport: `1280x800` (OMP bridge fixed viewport)
  - evidence: `browser-matrix-summary.json` plus per-target DOM, PNG screenshot, and log artifacts
  - checks: DOM ready/non-placeholder markers and visual-editor pass marker

## Promotion rules

- Missing `SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR` MUST fail closed with exit `127`.
- Evidence MUST include only configured targets from `dogfood-browser-matrix-readiness.json`.
- Every configured target MUST appear in evidence and include non-empty DOM, screenshot, and log artifacts.
- The profile MUST fail if any listed target has `visual_editor` other than `passed`.
- Unlisted browsers/devices remain unclaimed until a future OpenSpec adds target metadata, capture evidence, support-matrix wording, and final evidence-index coverage.

## Commands

In OMP JavaScript Eval, keep the bridge active for capture and its child tests:

```javascript
%load ./scripts/omp-browser-bridge.js
await runOmpBrowserRail({ command: ['./scripts/capture-dogfood-browser-matrix.sh'], artifactDir: 'target/e2e-all/omp-browser-matrix-capture' })
```

The capture command requires the live OMP bridge at `127.0.0.1:${SEAGLASS_OMP_BROWSER_PORT:-8234}` and starts/stops the app at `http://localhost:8090`; it writes `target/dogfood-browser-matrix/browser-matrix-summary.json` and DOM/PNG/log artifacts. After the capture succeeds, check the captured evidence with `SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR=target/dogfood-browser-matrix ./scripts/check-dogfood-readiness-profile.sh --profile browser-matrix`. The profile checker is read-only and does not require the browser bridge.

Run `./scripts/check-dogfood-browser-matrix.sh --self-test-fail-closed` and `./scripts/check-dogfood-browser-matrix.sh --self-test-unsupported-target` for the missing/unknown-target negative boundaries. A default browser shell-rail pass alone does not promote this matrix; keep the receipt pending without an actual capture and profile pass.

Actual 2026-10-02 capture, negative-boundary checks, and promotion-profile results are recorded in `evidence/final/2026-10-02-browser-matrix-omp-current-summary.txt`; the separate successful VM boot/app-HTTP rail is recorded in `evidence/final/2026-10-02-vm-app-matrix-current-summary.txt`.
