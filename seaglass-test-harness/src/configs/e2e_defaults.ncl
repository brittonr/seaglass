# Default E2E test configuration.
#
# Tests override values in tests/e2e_config.ncl at the workspace root.
# Missing keys inherit from these defaults via Nickel merge.
# All fields use `| default` so user values take precedence.

{
  app_url             | default = "http://localhost:8090",
  driver_url          | default = "http://127.0.0.1:8234/v1",
  ready_selector      | default = ".dock-tab",
  wasm_init_timeout_secs | default = 120,
  baselines_dir       | default = "tests/visual/baselines",
  captures_dir        | default = "tests/visual/captures",
  diffs_dir           | default = "tests/visual/diffs",
  build_profile       | default = "wasm-dev",
  pixel_threshold     | default = 100,
  boot_time_ceiling_secs | default = 0,
  retry_count          | default = 0,
}
