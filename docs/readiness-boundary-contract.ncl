let SharedProfileGuard = {
  public_production_status | String,
  required_by_default | Bool,
  gate | String,
} in
let SharedRedactionPolicy = {
  repo_owned_evidence | String,
  forbidden_repo_material | Array String,
} in
let ReadinessBoundaryContract = {
  profile_guard | SharedProfileGuard,
  redaction_policy | SharedRedactionPolicy,
  public_non_substitution_inputs | Array String,
  release_non_substitution_inputs | Array String,
} in
{
  profile_guard = {
    public_production_status = "unsupported-fail-closed",
    required_by_default = false,
    gate = "gate=null",
  },
  redaction_policy = {
    repo_owned_evidence = "redacted IDs, hashes, labels, placeholders, summaries, and checker receipts only",
    forbidden_repo_material = [
      "raw secrets",
      "credentials",
      "DSNs",
      "endpoints",
      "URLs",
      "object keys",
      "SQL",
      "table data",
      "request bodies",
      "response bodies",
      "headers",
      "cookies",
      "token material",
      "customer identifiers",
      "private contacts",
      "private operational material",
    ],
  },
  public_non_substitution_inputs = [
    "dogfood",
    "default-local",
    "optional-expensive",
    "connector-production",
    "staging",
    "synthetic",
    "local/container",
    "support-bundle",
    "assembler-only",
  ],
  release_non_substitution_inputs = [
    "Dogfood readiness",
    "optional-expensive gates",
    "connector support bundles",
    "default-off live-smoke receipts",
    "connector production-promotion receipts",
    "assembler outputs",
  ],
} | ReadinessBoundaryContract
