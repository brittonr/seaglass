let CoverageThresholds = {
  lines_percent | Number,
  functions_percent | Number,
  regions_percent | Number,
} in
let CoverageRatchetPolicy = {
  rail_name | String,
  measurement_command | String,
  summary_output | String,
  thresholds | CoverageThresholds,
  ratchet_rule | String,
  generated_reports | Array String,
  exclusions | Array String,
} in
{
  rail_name = "code-coverage-ratchet",
  measurement_command = "scripts/check-code-coverage-ratchet.sh --run",
  summary_output = "target/coverage/summary.json",
  thresholds = {
    lines_percent = 63.0,
    functions_percent = 55.0,
    regions_percent = 63.0,
  },
  ratchet_rule = "After a green coverage run, raise each threshold to the observed whole-percent floor when it improves; never lower a threshold unless generated-code/tooling scope changed and the commit explains why.",
  generated_reports = [
    "target/coverage/summary.json",
  ],
  exclusions = [
    "generated files and external dependencies are excluded by cargo-llvm-cov workspace reporting scope",
    "vendored source paths matching (^|/)vendor/ are ignored with cargo-llvm-cov --ignore-filename-regex",
    "browser-only ignored rails remain covered by their dedicated browser and visual profiles instead of this default nextest coverage rail",
  ],
} | CoverageRatchetPolicy
