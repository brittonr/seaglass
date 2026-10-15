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
      name = "pipeline contracts",
      contract_family = "Pipeline",
      positive_cases = ["seaglass-nickel/tests/evaluator.rs pipeline evaluation contracts"],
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
      name = "mapping contracts",
      contract_family = "MappingDocument",
      positive_cases = ["seaglass-nickel/tests/contract_ownership.rs authored mapping evaluator contract"],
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
      contract_family = "Pipeline",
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
      contract_family = "Pipeline",
      positive_cases = ["transforms.ncl helpers used by product presets"],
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
  ],
}