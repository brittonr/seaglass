let Outcome = [| 'good, 'bad |] in
let Layer = [| 'wire, 'manifest, 'planning, 'data_plane, 'policy, 'receipt, 'adapter |] in
let TestTarget = {
  package | String,
  binary | String,
  test | String,
} in
let Fixture = {
  id | String,
  outcome | Outcome,
  kind | String,
  layers | Array Layer,
  target | TestTarget,
  diagnostic | String,
  live_services_required | Bool,
} in
let target = fun package binary test => { package, binary, test } | TestTarget in
let good = fun id kind layers target => {
  id,
  outcome = 'good,
  kind,
  layers,
  target,
  diagnostic = "accepted",
  live_services_required = false,
} | Fixture in
let bad = fun id kind layers target diagnostic => {
  id,
  outcome = 'bad,
  kind,
  layers,
  target,
  diagnostic,
  live_services_required = false,
} | Fixture in
{
  layout_version | String = "1",
  readiness_rail | String = "scripts/check-plugin-conformance-suite.rs --self-test && scripts/check-plugin-conformance-suite.rs",
  dependencies | Array String = ["cargo", "nix shell for cargo-script shebang", "no live external services"],
  failure_handoff | String = "Attach fixture id, layer, expected diagnostic, and failing Rust test target.",
  fixtures | Array Fixture = [
    good "pure-transform-plan" "pure_transform_plan" [ 'wire, 'manifest, 'planning, 'receipt ]
      (target "seaglass-registry-model" "plugin_abi" "declarative_plugin_policy_lowers_supported_plan_without_data_plane_access"),
    good "provider-boundary-plan" "provider_boundary" [ 'planning, 'policy, 'receipt ]
      (target "seaglass-pipeline" "provider_boundary" "provider_backed_transform_builds_requests_lowers_plan_and_emits_receipt"),
    good "s3-fake-client" "object_store_s3" [ 'adapter, 'data_plane, 'receipt ]
      (target "seaglass-connector-s3" "lib" "tests::s3_object_store_provider_reads_and_writes_with_redacted_receipts"),
    bad "malformed-manifest" "manifest" [ 'manifest, 'wire ]
      (target "seaglass-registry-model" "plugin_abi" "negative_abi_limit_tests_cover_names_parameters_plans_payloads_and_endpoints")
      "manifest or ABI limits rejected",
    bad "abi-version-mismatch" "manifest" [ 'manifest, 'wire ]
      (target "seaglass-registry-model" "plugin_abi" "plugin_manifest_serializes_to_stable_golden_json")
      "golden ABI drift detected",
    bad "invalid-plan" "pure_transform_plan" [ 'planning, 'policy ]
      (target "seaglass-registry-model" "plugin_abi" "invalid_declarative_plans_fail_closed_before_lowering")
      "invalid plan rejected before lowering",
    bad "denied-capability" "host_policy" [ 'policy ]
      (target "seaglass-registry-model" "plugin_abi" "host_policy_denies_before_provider_invocation")
      "capability denied before provider invocation",
    bad "oversized-payload" "data_plane" [ 'data_plane, 'policy ]
      (target "seaglass-registry-model" "plugin_abi" "negative_abi_limit_tests_cover_names_parameters_plans_payloads_and_endpoints")
      "payload exceeds host ABI limits",
    bad "redaction-leak" "receipt" [ 'receipt ]
      (target "seaglass-pipeline" "provider_boundary" "provider_receipts_redact_sensitive_references")
      "raw secret material absent from receipt serialization",
  ],
}
