let reviewed_revision_value = "d87153a1bbfe4c3469b2dee6fb5512eafa812d88" in
let expected_catalog_count_value = 72 in
let allowed_lint_names = [
  "compound_assertion",
  "ignored_result",
  "drop_must_use",
  "fallible_int_fallback",
  "no_unwrap",
  "no_panic",
  "no_todo",
  "unjustified_no_todo_allow",
  "no_recursion",
  "unchecked_narrowing",
  "unchecked_division",
  "unbounded_loop",
  "catch_all_on_enum",
  "foreign_enum_catch_all",
  "fragile_exhaustive_enum_match",
  "state_machine_exhaustiveness",
  "explicit_defaults",
  "unbounded_channel",
  "unbounded_collection_growth",
  "assertion_density",
  "raw_arithmetic_overflow",
  "sentinel_fallback",
  "public_unsafe_api",
  "defaulting_trait_method",
  "acronym_style",
  "bool_naming",
  "negated_predicate",
  "numeric_units",
  "underscore_in_module_filename",
  "non_trait_imports",
  "renamed_imports",
  "path_segment_repetition",
  "float_for_currency",
  "clone_then_borrow",
  "allocation_in_loop",
  "function_length",
  "magic_number",
  "excessive_file_length",
  "module_file_count",
  "nested_conditionals",
  "platform_dependent_cast",
  "usize_in_public_api",
  "borrowed_argument_types",
  "deref_polymorphism",
  "too_many_parameters",
  "fat_trait",
  "concrete_construction_in_core",
  "type_accumulation",
  "compound_condition",
  "unjustified_allow",
  "ambiguous_params",
  "primitive_domain_alias",
  "raw_domain_value",
  "newtype_invariant_bypass",
  "ambient_clock",
  "ambient_env",
  "ambient_random",
  "global_state_in_core",
  "impure_call_in_core",
  "interior_mutability_in_core",
  "logging_in_core",
  "missing_const_fn",
  "mutating_input_in_pure",
  "nondeterministic_output",
  "pure_attr_contract",
  "resource_return_from_core",
  "spawn_in_core",
  "zero_alloc_attr_contract",
  "verified_purity",
  "contradictory_time",
  "multi_lock_ordering",
  "ignored_join_handle",
] in
let NonEmptyString = fun label value =>
  if std.is_string value && std.string.length (std.string.trim value) > 0 then
    value
  else
    std.contract.blame_with_message "expected a non-empty string" label
in
let ReviewedRevision = fun label value =>
  if value == reviewed_revision_value then
    value
  else
    std.contract.blame_with_message "unexpected Octet revision" label
in
let CatalogCount = fun label value =>
  if value == expected_catalog_count_value then
    value
  else
    std.contract.blame_with_message "unexpected Octet catalog count" label
in
let LintName = fun label value =>
  if std.is_string value && std.array.elem value allowed_lint_names then
    value
  else
    std.contract.blame_with_message "unknown Octet lint" label
in
let PromotionState = fun label value =>
  if std.is_string value && std.array.elem value ["enforced", "review-required"] then
    value
  else
    std.contract.blame_with_message "invalid Octet promotion state" label
in
let LintEntry = {
  name | LintName,
  promotion_state | PromotionState,
  owner | NonEmptyString,
  disposition | NonEmptyString,
  evidence_command | NonEmptyString,
  promotion_criteria | NonEmptyString,
} in
{
  Rollout = {
    schema_version | Number,
    source | {
      repository | NonEmptyString,
      reviewed_revision | ReviewedRevision,
      catalog_count | CatalogCount,
      catalog_document | NonEmptyString,
    },
    existing_enforced | Array LintEntry,
    newly_reviewed | Array LintEntry,
  },
  allowed_lints = allowed_lint_names,
  expected_catalog_count = expected_catalog_count_value,
  reviewed_revision = reviewed_revision_value,
}
