let Capability = [|
  'pure_transform_plan,
  'materialized_run,
  'source_read,
  'sink_write,
  'scalar_udf,
  'batch_udf,
  'trusted_native_executor,
  'filesystem_read,
  'filesystem_write,
  'network,
  'credential_ref,
  'clock,
  'cache_read,
  'cache_write,
  'transactional_write,
|] in
let AdapterKind = [| 'static_native, 'extism_wasm, 'trusted_native |] in
let ProductKind = [|
  'static_native_built_in,
  'declarative_transform_plan_provider,
  'materialized_data_provider,
  'source_provider,
  'sink_provider,
  'built_in_steel_evaluator,
|] in
let NonEmpty = String | std.contract.from_predicate (fun value => std.string.length value > 0) in
let Blake3Hex = String | std.contract.from_predicate (fun value =>
  std.string.length value == 64
) in
let Artifact = {
  reference | NonEmpty,
  blake3_hash | Blake3Hex,
} in
let Provenance = {
  source | String,
  signer | String,
  signature_ref | String,
  build_id | String,
} in
let PluginInstallRecord = {
  provider_name | NonEmpty,
  provider_version | NonEmpty,
  abi_version | NonEmpty,
  artifact | Artifact,
  allowed_capabilities | Array Capability,
  policy_fingerprint | NonEmpty,
  product_kind | ProductKind,
  adapter | AdapterKind,
  provenance | Provenance,
  owner | NonEmpty,
  review_notes | String,
} in
let PluginInstallLockfile = {
  version | NonEmpty,
  plugins | Array PluginInstallRecord,
} in
{
  version = "1",
  plugins = [
    {
      provider_name = "example-declarative-provider",
      provider_version = "0.1.0",
      abi_version = "seaglass-plugin-abi-v1",
      artifact = {
        reference = "host://plugins/example-declarative-provider.wasm",
        blake3_hash = "0000000000000000000000000000000000000000000000000000000000000000",
      },
      allowed_capabilities = [ 'pure_transform_plan ],
      policy_fingerprint = "policy:declarative-plan-only:v1",
      product_kind = 'declarative_transform_plan_provider,
      adapter = 'extism_wasm,
      provenance = {
        source = "local fixture",
        signer = "",
        signature_ref = "",
        build_id = "fixture-build",
      },
      owner = "plugin-system",
      review_notes = "Signature/provenance fields are descriptive; BLAKE3 content hash remains mandatory.",
    },
  ],
} | PluginInstallLockfile
