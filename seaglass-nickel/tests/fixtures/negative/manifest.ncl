# Negative Nickel fixture manifest.
#
# This manifest is intentionally Nickel so fixture-family coverage is checked by
# the same configuration language as the authored inputs it describes.

let NegativeFixture = {
  path | String,
  evaluator | String,
  expected_substrings | Array String,
} in
let FixtureFamily = {
  name | String,
  contract_family | String,
  positive_cases | Array String,
  negative_cases | Array NegativeFixture,
  reviewed_exception | String | optional,
} in
{
  families | Array FixtureFamily = [
    {
      name = "pipeline examples",
      contract_family = "PipelineStrict",
      positive_cases = [
        "examples/*.ncl",
        "examples/pipelines/*.ncl",
        "examples/true-e2e-demo/*.ncl",
      ],
      negative_cases = [
        {
          path = "seaglass-nickel/tests/fixtures/negative/pipeline/missing-pipeline-array.ncl",
          evaluator = "pipeline",
          expected_substrings = ["pipeline"],
        },
        {
          path = "seaglass-nickel/tests/fixtures/negative/pipeline/bad-input-format.ncl",
          evaluator = "pipeline",
          expected_substrings = ["csv", "parquet", "xml"],
        },
      ],
    },
    {
      name = "mapping examples",
      contract_family = "MappingStrict",
      positive_cases = [
        "examples/mappings/customer_mapping.ncl",
        "examples/mappings/customer_mapping_v2.ncl",
      ],
      negative_cases = [
        {
          path = "seaglass-nickel/tests/fixtures/negative/mapping/missing-metadata.ncl",
          evaluator = "mapping",
          expected_substrings = ["metadata"],
        },
        {
          path = "seaglass-nickel/tests/fixtures/negative/mapping/empty-source-field-array.ncl",
          evaluator = "mapping",
          expected_substrings = ["source_field", "non-empty"],
        },
      ],
    },
    {
      name = "pipeline presets",
      contract_family = "PipelineStrict",
      positive_cases = [
        "presets/data_cleaning.ncl with columns",
        "presets/csv_to_parquet.ncl with src/dst",
        "presets/field_mapping.ncl with mappings",
      ],
      negative_cases = [
        {
          path = "seaglass-nickel/tests/fixtures/negative/presets/data-cleaning-missing-columns.ncl",
          evaluator = "pipeline",
          expected_substrings = ["columns"],
        },
      ],
    },
    {
      name = "stdlib transform helpers",
      contract_family = "PipelineStrict",
      positive_cases = ["transforms.ncl helpers used by example pipelines and presets"],
      negative_cases = [
        {
          path = "seaglass-nickel/tests/fixtures/negative/stdlib/indexed-non-array.ncl",
          evaluator = "pipeline",
          expected_substrings = ["array"],
        },
      ],
    },
    {
      name = "docs rail metadata",
      contract_family = "DocsRailMetadata",
      positive_cases = ["docs/full-test-harness.ncl metadata gate"],
      negative_cases = [
        {
          path = "docs/fixtures/docs-contracts/negative/invalid-kind.ncl",
          evaluator = "nickel",
          expected_substrings = ["coverage kind"],
        },
        {
          path = "docs/fixtures/docs-contracts/negative/empty-positive-cases.ncl",
          evaluator = "nickel",
          expected_substrings = ["non-empty array"],
        },
        {
          path = "docs/fixtures/docs-contracts/negative/empty-evidence.ncl",
          evaluator = "nickel",
          expected_substrings = ["non-empty array"],
        },
        {
          path = "docs/fixtures/docs-contracts/negative/invalid-evidence-path.ncl",
          evaluator = "nickel",
          expected_substrings = ["repository-relative evidence path"],
        },
      ],
    },
    {
      name = "generated registry contracts",
      contract_family = "RegistryGeneratedContracts",
      positive_cases = ["seaglass-config-nickel registry contract tests"],
      negative_cases = [
        {
          path = "seaglass-config-nickel/tests/registrycontracts/first.rs",
          evaluator = "source",
          expected_substrings = [
            "registry_contract_rejects_missing_required_param",
            "registry_contract_owner_rejects_type_mismatches",
          ],
        },
        {
          path = "seaglass-config-nickel/tests/registrycontracts/second.rs",
          evaluator = "source",
          expected_substrings = [
            "abi_operation_contract_rejects_array_and_object_parameter_classes",
          ],
        },
      ],
    },
  ],
}