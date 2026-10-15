let contracts = import "../../../contracts/nickel_artifact_customs.ncl" in
{
  purpose = "Bad customs policy claiming runtime support",
  selected_slice = "schema-catalog-and-export-manifest",
  checker = "scripts/check-nickel-artifact-customs.sh",
  candidates = [
    {
      id = "schema-catalog-index",
      class = "generated-contract",
      artifact_path = "seaglass-config-nickel/src/contracts/generated/schema-catalog.ncl",
      owner = "seaglass-config-nickel schema catalog",
      support_label = "public-production",
      contract_family = "schema-catalog",
      allowed_import_scope = "none",
      positive_examples = ["docs/nickel-artifact-customs.ncl"],
      negative_examples = ["docs/fixtures/nickel-artifact-customs/negative/unsupported-support-label.ncl"],
      evidence = [".cairn/archive/2026-07-04-adopt-schema-backed-nickel-contract-catalog/evidence/catalog-fixtures.txt"],
      runtime_support_boundary = "No runtime support is claimed.",
      failure_handoff = "Use a customs support label.",
    },
  ],
} | contracts.CustomsPolicy
