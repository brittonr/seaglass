let contracts = import "../../../contracts/nickel_artifact_customs.ncl" in
{
  purpose = "Bad customs policy missing evidence",
  selected_slice = "schema-catalog-and-export-manifest",
  checker = "scripts/check-nickel-artifact-customs.sh",
  candidates = [
    {
      id = "schema-catalog-index",
      class = "generated-contract",
      artifact_path = "seaglass-config-nickel/src/contracts/generated/schema-catalog.ncl",
      owner = "seaglass-config-nickel schema catalog",
      support_label = "metadata-only",
      contract_family = "schema-catalog",
      allowed_import_scope = "none",
      positive_examples = ["docs/nickel-artifact-customs.ncl"],
      negative_examples = ["docs/fixtures/nickel-artifact-customs/negative/missing-evidence.ncl"],
      evidence = [],
      runtime_support_boundary = "No runtime support is claimed.",
      failure_handoff = "Add evidence before promotion.",
    },
  ],
} | contracts.CustomsPolicy
