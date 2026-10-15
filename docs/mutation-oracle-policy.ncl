let MutationScope = {
  path | String,
  semantic_class | String,
} in
let MutationBudget = {
  maximum_mutants | Number,
  total_seconds | Number,
  per_mutant_seconds | Number,
  jobs | Number,
  build_jobs | Number,
} in
let MutationAcceptance = {
  semantic_mutants_must_be_killed | Bool,
  survivors_require_triage | Bool,
  crashes_are_distinct | Bool,
} in
let MutationOraclePolicy = {
  schema | String,
  cargo_mutants_version | String,
  package | String,
  scope | Array MutationScope,
  examine_regex | String,
  test_tool | String,
  test_args | Array String,
  budget | MutationBudget,
  acceptance | MutationAcceptance,
  triage_manifest | String,
  receipt_path | String,
} in
{
  schema = "seaglass.mutation-oracle-policy.v1",
  cargo_mutants_version = "27.1.0",
  package = "seaglass-sql",
  scope = [
    {
      path = "seaglass-sql/src/oracle_support.rs",
      semantic_class = "comparison-and-numeric-tolerance",
    },
    {
      path = "seaglass-sql/src/engine/normalizer.rs",
      semantic_class = "planner-normalization",
    },
    {
      path = "seaglass-sql/src/sql/runner.rs",
      semantic_class = "query-executor",
    },
  ],
  examine_regex = "oracle_support\\.rs|normalizer\\.rs:19:5|runner\\.rs:87:9",
  test_tool = "nextest",
  test_args = [
    "--lib",
    "--test",
    "prop_metamorphic",
    "--test",
    "prop_sql_self_oracle",
    "--test",
    "propertytests",
  ],
  budget = {
    maximum_mutants = 22,
    total_seconds = 3600,
    per_mutant_seconds = 90,
    jobs = 1,
    build_jobs = 1,
  },
  acceptance = {
    semantic_mutants_must_be_killed = true,
    survivors_require_triage = true,
    crashes_are_distinct = true,
  },
  triage_manifest = "docs/mutation-oracle-triage.json",
  receipt_path = "target/mutation-oracle/receipt.json",
} | MutationOraclePolicy
