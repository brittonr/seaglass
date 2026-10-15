let Classification = [| 'introduced_regression, 'pre_existing_toolchain, 'environment_blocker |] in
let Blocker = {
  skipped_package | String,
  reason | String,
  owner | String,
  classification | Classification,
} in
let FailureClassification = {
  introduced_regression | String,
  pre_existing_toolchain | String,
  environment_blocker | String,
  fail_closed_unclassified | Bool,
} in
let WorkspaceNextestCiRail = {
  rail_name | String,
  rail_command | String,
  owned_blockers | Array Blocker,
  failure_classification | FailureClassification,
} in
{
  rail_name = "workspace-nextest-ci-rail",
  rail_command = "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run --workspace -P ci",
  owned_blockers = [
    {
      skipped_package = "seaglass-daemon",
      reason = "linker can fail with environment-specific bus error before workspace tests complete; keep exact package named until daemon linker rail is stable",
      owner = "seaglass maintainers",
      classification = 'environment_blocker,
    },
    {
      skipped_package = "workspace",
      reason = "standalone workspace test paths can fail before touched packages on pre-existing polars feature unification/toolchain debt; a metadata check never substitutes for running the broad rail",
      owner = "seaglass maintainers",
      classification = 'pre_existing_toolchain,
    },
  ],
  failure_classification = {
    introduced_regression = "fail the rail and keep the change unclaimed until fixed",
    pre_existing_toolchain = "record package/reason/owner/evidence path and keep the blocker owned",
    environment_blocker = "record host/toolchain details plus next action; do not count as touched-code pass evidence",
    fail_closed_unclassified = true,
  },
} | WorkspaceNextestCiRail
