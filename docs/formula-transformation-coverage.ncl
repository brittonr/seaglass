let SupportState = [| 'supported, 'unsupported, 'deferred, 'removed, 'compatibility_only |] in
let OperationKind = [| 'formula, 'transformation |] in
let RuntimeSurface = [| 'core, 'pipeline, 'cli, 'nickel, 'wasm, 'web, 'docs |] in
let TestKind = [| 'positive, 'negative, 'property, 'checker_fixture |] in
let TestTarget = {
  package | String,
  binary | String,
  test | String,
  kind | TestKind,
} in
let CoverageItem = {
  id | String,
  kind | OperationKind,
  owner | String,
  source_paths | Array String,
  support_state | SupportState,
  surfaces | Array RuntimeSurface,
  positive_targets | Array TestTarget,
  negative_targets | Array TestTarget,
  rationale | String,
  follow_up | String,
} in
let supported_transform = fun id positive negative source_paths => {
  id,
  kind = 'transformation,
  owner = "seaglass-pipeline",
  source_paths,
  support_state = 'supported,
  surfaces = [ 'pipeline ],
  positive_targets = [ positive ],
  negative_targets = [ negative ],
  rationale = "Supported transformation operation with semantic positive and fail-closed negative tests.",
  follow_up = "",
} | CoverageItem in
let supported_formula = fun id positive negative source_paths => {
  id,
  kind = 'formula,
  owner = "seaglass-pipeline",
  source_paths,
  support_state = 'supported,
  surfaces = [ 'pipeline ],
  positive_targets = [ positive ],
  negative_targets = [ negative ],
  rationale = "Supported formula/expression operation with semantic positive and fail-closed negative tests.",
  follow_up = "",
} | CoverageItem in
let target = fun binary test kind => {
  package = "seaglass-pipeline",
  binary,
  test,
  kind,
} | TestTarget in
{
  source_inventory | Array String = [
    "transformation:RenameColumn",
    "transformation:RemoveColumn",
    "transformation:ReorderColumns",
    "transformation:Filter",
    "transformation:Sort",
    "transformation:Deduplicate",
    "transformation:Join",
    "transformation:ConditionalSplit",
    "formula:arithmetic_multiply",
    "formula:string_concat",
    "formula:case_expression",
    "formula:coalesce",
    "formula:boolean_comparison",
    "formula:abs_function",
  ],
  items | Array CoverageItem = [
    supported_transform "transformation:RenameColumn"
      (target "schema_ops" "rename_column_changes_name" 'positive)
      (target "schema_ops" "rename_missing_new_name_errors" 'negative)
      [ "seaglass-pipeline/tests/schema_ops.rs", "seaglass-types/src/parsed/transform_type.rs" ],
    supported_transform "transformation:RemoveColumn"
      (target "schema_ops" "remove_single_column" 'positive)
      (target "schema_ops" "remove_missing_columns_key_errors" 'negative)
      [ "seaglass-pipeline/tests/schema_ops.rs", "seaglass-types/src/parsed/transform_type.rs" ],
    supported_transform "transformation:ReorderColumns"
      (target "schema_ops" "reorder_columns_reverses_order" 'positive)
      (target "schema_ops" "reorder_no_params_errors" 'negative)
      [ "seaglass-pipeline/tests/schema_ops.rs", "seaglass-types/src/parsed/transform_type.rs" ],
    supported_transform "transformation:Filter"
      (target "row_ops" "filter_keeps_matching_rows" 'positive)
      (target "row_ops" "filter_no_where_clause_errors" 'negative)
      [ "seaglass-pipeline/tests/row_ops.rs", "seaglass-types/src/parsed/transform_type.rs" ],
    supported_transform "transformation:Sort"
      (target "row_ops" "sort_ascending" 'positive)
      (target "row_ops" "sort_invalid_nulls_last_errors" 'negative)
      [ "seaglass-pipeline/tests/row_ops.rs", "seaglass-types/src/parsed/transform_type.rs" ],
    supported_transform "transformation:Deduplicate"
      (target "row_ops" "deduplicate_removes_exact_duplicates" 'positive)
      (target "row_ops" "deduplicate_invalid_keep_errors" 'negative)
      [ "seaglass-pipeline/tests/row_ops.rs", "seaglass-types/src/parsed/transform_type.rs" ],
    supported_transform "transformation:Join"
      (target "join_execution" "join_inner_same_source" 'positive)
      (target "join_execution" "join_missing_join_source_errors" 'negative)
      [ "seaglass-pipeline/tests/join_execution.rs", "seaglass-types/src/parsed/transform_type.rs" ],
    supported_transform "transformation:ConditionalSplit"
      (target "conditional_split" "split_pipeline_three_nodes" 'positive)
      (target "conditional_split" "unmatched_ref_to_non_split_node_errors" 'negative)
      [ "seaglass-pipeline/tests/conditional_split.rs", "seaglass-types/src/parsed/transform_type.rs" ],
    supported_formula "formula:arithmetic_multiply"
      (target "computed_column" "test_arithmetic_multiply" 'positive)
      (target "computed_column" "test_type_error_arithmetic_on_string" 'negative)
      [ "seaglass-pipeline/tests/computed_column.rs", "seaglass-sql/src" ],
    supported_formula "formula:string_concat"
      (target "computed_column" "test_string_concat" 'positive)
      (target "computed_column" "test_type_error_arithmetic_on_string" 'negative)
      [ "seaglass-pipeline/tests/computed_column.rs", "seaglass-sql/src" ],
    supported_formula "formula:case_expression"
      (target "computed_column" "test_case_expression" 'positive)
      (target "computed_column" "test_type_error_arithmetic_on_string" 'negative)
      [ "seaglass-pipeline/tests/computed_column.rs", "seaglass-sql/src" ],
    supported_formula "formula:coalesce"
      (target "computed_column" "test_null_handling_coalesce" 'positive)
      (target "computed_column" "test_type_error_arithmetic_on_string" 'negative)
      [ "seaglass-pipeline/tests/computed_column.rs", "seaglass-sql/src" ],
    supported_formula "formula:boolean_comparison"
      (target "computed_column" "test_boolean_comparison" 'positive)
      (target "computed_column" "test_type_error_arithmetic_on_string" 'negative)
      [ "seaglass-pipeline/tests/computed_column.rs", "seaglass-sql/src" ],
    supported_formula "formula:abs_function"
      (target "computed_column" "test_abs_function" 'positive)
      (target "computed_column" "test_type_error_arithmetic_on_string" 'negative)
      [ "seaglass-pipeline/tests/computed_column.rs", "seaglass-sql/src" ],
  ],
}
