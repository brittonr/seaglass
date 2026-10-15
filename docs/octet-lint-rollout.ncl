let C = import "contracts/octet_lint_rollout.ncl" in
let existing_names = [
  "compound_assertion",
  "function_length",
  "acronym_style",
  "numeric_units",
  "magic_number",
  "excessive_file_length",
  "module_file_count",
  "underscore_in_module_filename",
  "non_trait_imports",
  "renamed_imports",
  "path_segment_repetition",
  "unbounded_loop",
  "compound_condition",
  "verified_purity",
  "unjustified_allow",
  "nested_conditionals",
  "assertion_density",
  "multi_lock_ordering",
  "explicit_defaults",
  "unbounded_channel",
  "unbounded_collection_growth",
  "sentinel_fallback",
  "usize_in_public_api",
  "borrowed_argument_types",
  "deref_polymorphism",
  "clone_then_borrow",
  "too_many_parameters",
  "negated_predicate",
  "bool_naming",
  "ignored_result",
  "drop_must_use",
  "fallible_int_fallback",
  "unchecked_narrowing",
  "unchecked_division",
  "contradictory_time",
  "ambient_clock",
  "catch_all_on_enum",
  "platform_dependent_cast",
  "float_for_currency",
  "ambiguous_params",
  "raw_arithmetic_overflow",
  "no_unwrap",
  "no_panic",
  "public_unsafe_api",
  "no_todo",
  "unjustified_no_todo_allow",
  "no_recursion",
] in
let newly_available = [
  {
    name = "foreign_enum_catch_all",
    disposition = "Review foreign-enum compatibility before deny promotion.",
  },
  {
    name = "fragile_exhaustive_enum_match",
    disposition = "Inventory deliberate closed enums before deny promotion.",
  },
  {
    name = "state_machine_exhaustiveness",
    disposition = "Define marked state-machine scopes and fixtures before promotion.",
  },
  {
    name = "defaulting_trait_method",
    disposition = "Review trait substitution contracts before promotion.",
  },
  {
    name = "allocation_in_loop",
    disposition = "Measure hot-loop ownership and acceptable setup allocation first.",
  },
  {
    name = "fat_trait",
    disposition = "Inventory public trait compatibility before interface splits.",
  },
  {
    name = "concrete_construction_in_core",
    disposition = "Declare reviewed functional-core scopes before promotion.",
  },
  {
    name = "type_accumulation",
    disposition = "Classify generated and compatibility surfaces before promotion.",
  },
  {
    name = "primitive_domain_alias",
    disposition = "Run nominal-domain inventory before any deny decision.",
  },
  {
    name = "raw_domain_value",
    disposition = "Register domain values and boundary exemptions before promotion.",
  },
  {
    name = "newtype_invariant_bypass",
    disposition = "Review constructor and serialization compatibility before promotion.",
  },
  {
    name = "ambient_env",
    disposition = "Inventory shell-owned environment reads before promotion.",
  },
  {
    name = "ambient_random",
    disposition = "Inventory shell-owned identifier generation before promotion.",
  },
  {
    name = "global_state_in_core",
    disposition = "Declare core scopes and test deterministic alternatives first.",
  },
  {
    name = "impure_call_in_core",
    disposition = "Declare core scopes and effect boundaries before promotion.",
  },
  {
    name = "interior_mutability_in_core",
    disposition = "Review cache and synchronization boundaries before promotion.",
  },
  {
    name = "logging_in_core",
    disposition = "Declare core scopes and explicit diagnostic outputs first.",
  },
  {
    name = "missing_const_fn",
    disposition = "Keep advisory until value and compile-cost evidence exists.",
  },
  {
    name = "mutating_input_in_pure",
    disposition = "Mark pure contexts and add mutation-negative fixtures first.",
  },
  {
    name = "nondeterministic_output",
    disposition = "Inventory ordered-output boundaries before promotion.",
  },
  {
    name = "pure_attr_contract",
    disposition = "Pilot purity attributes on bounded functions before promotion.",
  },
  {
    name = "resource_return_from_core",
    disposition = "Declare core scopes and resource adapters before promotion.",
  },
  {
    name = "spawn_in_core",
    disposition = "Declare core scopes and shell-owned scheduling before promotion.",
  },
  {
    name = "zero_alloc_attr_contract",
    disposition = "Pilot zero-allocation attributes with focused fixtures first.",
  },
  {
    name = "ignored_join_handle",
    disposition = "Inventory detached task policy and teardown ownership first.",
  },
] in
let make_existing = fun lint_name => {
  name = lint_name,
  promotion_state = "enforced",
  owner = "Seaglass maintainers",
  disposition = "Retain the reviewed deny-level policy from the prior catalog.",
  evidence_command = "./scripts/octet-check.sh -p seaglass-constants -- --lib",
  promotion_criteria = "Keep deny unless a reviewed Cairn change records a bounded compatibility exception.",
} in
let make_promoted = fun item => {
  name = item.name,
  promotion_state = "enforced",
  owner = "Seaglass maintainers",
  disposition = "Deny promotion completed after the workspace finding drain. Prior review note: %{item.disposition}",
  evidence_command = "./scripts/octet-check.sh",
  promotion_criteria = "Keep deny unless a reviewed Cairn change records a bounded item-level compatibility exception.",
} in
{
  schema_version = 1,
  source = {
    repository = "github:OnixResearch/octet",
    reviewed_revision = C.reviewed_revision,
    catalog_count = C.expected_catalog_count,
    catalog_document = "docs/lint-reference.md at the reviewed Octet revision",
  },
  existing_enforced =
    (std.array.map make_existing existing_names) @
    (std.array.map make_promoted newly_available),
  newly_reviewed = [],
} | C.Rollout
