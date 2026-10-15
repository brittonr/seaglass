let contracts = import "contracts/nickel_export_artifacts.ncl" in
{
  purpose = "Declare selected Nickel export artifacts for freshness checking",
  selected_slice = "schema-catalog-generated-index",
  shell = "scripts/check-nickel-export-artifacts.sh",
  jobs = [
    {
      name = "schema-catalog-index",
      source = "seaglass-config-nickel/src/schema_contract_catalog.rs",
      deps = [
        "seaglass-config-nickel/src/rust_derived_contracts.rs",
        "seaglass-config-nickel/src/contracts/generated/agent-session.ncl",
        "seaglass-config-nickel/src/contracts/generated/mcp.ncl",
        "seaglass-config-nickel/src/contracts/generated/receipt.ncl",
      ],
      contract_mode = "schema-catalog",
      format = "nickel",
      output = "seaglass-config-nickel/src/contracts/generated/schema-catalog.ncl",
      freshness = "check-only",
      owner = "seaglass-config-nickel schema catalog",
      failure_handoff = "Run scripts/check-nickel-export-artifacts.sh and inspect the generated schema catalog diff before updating checked-in artifacts.",
    },
  ],
} | contracts.ExportManifest
