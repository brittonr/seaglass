# Polars feature donor rails

Goal: keep focused Polars-backed verification rails from relying on hidden Cargo feature donors.

The workspace pins the Rust Polars family to exact `0.55.2`. It enables no Polars `streaming` or `new_streaming` feature.

Eight crates carry reviewed wasm adaptations: `polars-{async,core,expr,io,lazy,mem-engine,plan,utils}`. `polars-ops` uses its registry source.

The selected rail for this slice is `seaglass-pipeline-tigerstyle-donor-root`. Its source of truth is `docs/polars-feature-donor-rails.ncl`; do not copy donor-root commands from `AGENTS.md` or archived evidence without updating that manifest first.

## Commands

Validate metadata and positive/negative fixtures:

```bash
scripts/check-polars-feature-donor-rails.sh
scripts/check-polars-feature-donor-rails.sh --self-test
```

Render the selected focused command without replaying Tiger Style:

```bash
scripts/check-polars-feature-donor-rails.sh --dry-run-command
```

## Evidence classification

Closeout evidence for this rail must classify failures before using them:

- `selected-crate-regression`: touched `seaglass-pipeline` code caused the failure.
- `donor-resolution-failure`: donor metadata or command shape is missing/unknown/mismatched.
- `patched-polars-blocker`: patched/upstream Polars or Tokio diagnostics occur before selected-crate evidence.
- `target-mismatch`: a native-only donor rail is used as wasm evidence.
- `broad-workspace-noise`: command widens to unbounded `--workspace` without explicit selected packages and donors.
- `unrelated-workspace-noise`: another package backlog appears after selected rail scope; name the next focused check instead.

This rail does not approve product-code dependencies on donor roots. It records existing feature coupling so later changes can retire it deliberately.
