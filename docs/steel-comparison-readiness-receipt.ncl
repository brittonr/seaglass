let ComparisonStatus = enum { advisory-pass, advisory-fail, blocked } in
let SteelComparisonReceipt = {
  profile | String,
  command | String,
  revision | String,
  exit_status | Number,
  checker | String,
  source_artifacts | Array String,
  non_promoting | Bool,
  status | ComparisonStatus,
  public_production_claim | Bool,
} in
{
  profile = "default-local",
  command = "scripts/check-dogfood-readiness-profile.sh --profile default-local",
  revision = "example-revision",
  exit_status = 0,
  checker = "scripts/check-dogfood-readiness-profile.sh",
  source_artifacts = ["docs/dogfood-readiness-profiles.json", "target/dogfood-readiness/default-local.log"],
  non_promoting = true,
  status = 'advisory-pass,
  public_production_claim = false,
} | SteelComparisonReceipt
