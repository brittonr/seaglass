let contracts = import "../../../contracts/nickel_export_artifacts.ncl" in
{
  purpose = "Bad export manifest with unsafe output path",
  selected_slice = "schema-catalog-generated-index",
  shell = "scripts/check-nickel-export-artifacts.sh",
  jobs = [
    {
      name = "schema-catalog-index",
      source = "seaglass-config-nickel/src/schema_contract_catalog.rs",
      deps = [],
      contract_mode = "schema-catalog",
      format = "nickel",
      output = "target/schema-catalog.ncl",
      freshness = "check-only",
      owner = "seaglass-config-nickel schema catalog",
      failure_handoff = "Use a checked-in generated contracts output path.",
    },
  ],
} | contracts.ExportManifest
