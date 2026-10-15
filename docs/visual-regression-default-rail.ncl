let VisualRail = {
  rail_name | String,
  bounded_command | String,
  full_suite_command | String,
  baseline_refresh_command | String,
  preconditions | Array String,
  critical_baselines | Array String,
  refresh_review_required | Bool,
  refresh_decision_fields | Array String,
} in
{
  rail_name = "visual-regression-default",
  bounded_command = "cargo nextest run -p seaglass-test-harness -P visual-regression-default --run-ignored only",
  full_suite_command = "cargo nextest run -p seaglass-test-harness -E 'test(visual_)' --run-ignored all -j1",
  baseline_refresh_command = "scripts/update_visual_baselines.sh --dry-run --baseline <name>",
  preconditions = ["OMP JavaScript Eval: %load ./scripts/omp-browser-bridge.js; await runOmpBrowserRail({ command: ['./scripts/run-browser-e2e-default-rail.sh'] })", "captures", "diffs"],
  critical_baselines = [
    "visual_pipeline_editor",
    "visual_flow_view",
    "visual_validation_panel",
    "visual_data_table_region",
    "visual_status_bar_region",
    "visual_transformation_controls_region",
  ],
  refresh_review_required = true,
  refresh_decision_fields = ["command", "revision", "captures", "diffs", "owner", "decision", "next_action"],
} | VisualRail
