let contracts = import "../../../contracts/nickel_export_artifacts.ncl" in
{
  purpose = "Bad export manifest with unsupported format",
  selected_slice = "schema-catalog-generated-index",
  shell = "scripts/check-nickel-export-artifacts.sh",
  jobs = [
    {
      name = "schema-catalog-index",
      source = "seaglass-config-nickel/src/schema_contract_catalog.rs",
      deps = [],
      contract_mode = "schema-catalog",
      format = "yaml",
      output = "seaglass-config-nickel/src/contracts/generated/schema-catalog.ncl",
      freshness = "check-only",
      owner = "seaglass-config-nickel schema catalog",
      failure_handoff = "Use a supported export format.",
    },
  ],
} | contracts.ExportManifest
