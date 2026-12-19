#[test]
fn strict_pipeline_mode_accepts_reserved_ids_with_tagged_references() {
    let pipeline: seaglass_types::pipeline::Pipeline =
        seaglass_config_nickel::evaluate_pipeline_strict_str(
            r#"{
          version = "0.1.0",
          pipeline = [
            { id = "original", name = "A" },
            { id = "file", name = "B", input_source = { Node = "original" } },
            { id = "child", name = "C", input_source = { Node = "file" } },
          ],
        }"#,
        )
        .must("typed references disambiguate built-in source names");
    assert_eq!(
        pipeline.pipeline[1].input_source,
        seaglass_types::pipeline::InputSource::Node("original".try_into().must("valid fixture ID"))
    );
    assert_eq!(
        pipeline.pipeline[2].input_source,
        seaglass_types::pipeline::InputSource::Node("file".try_into().must("valid fixture ID"))
    );
}

#[test]
fn strict_pipeline_mode_rejects_unmatched_reference_without_split_source() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [
                { id = "node-a", name = "A" },
                { id = "node-b", name = "B", input_source = "node-a:unmatched" },
              ],
            }"#,
            "unmatched source requires ConditionalSplit",
        ),
        "ConditionalSplit",
    );
}

#[test]
fn strict_pipeline_mode_rejects_unmatched_reference_from_disabled_split_source() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [
                {
                  id = "node-a",
                  name = "A",
                  transformations = [{ "type" = "ConditionalSplit", enabled = false, index = 0 }],
                },
                { id = "node-b", name = "B", input_source = "node-a:unmatched" },
              ],
            }"#,
            "unmatched source requires enabled ConditionalSplit",
        ),
        "enabled ConditionalSplit",
    );
}

#[test]
fn strict_pipeline_mode_rejects_conditional_split_without_condition() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{
                id = "node-a",
                name = "A",
                transformations = [{ "type" = "ConditionalSplit", index = 0 }],
              }],
            }"#,
            "ConditionalSplit without condition should fail",
        ),
        "params.where_clause or params.condition",
    );
}

#[test]
fn strict_pipeline_mode_rejects_ambiguous_conditional_split_condition_sources() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{
                id = "node-a",
                name = "A",
                transformations = [{
                  "type" = "ConditionalSplit",
                  params = { where_clause = "age >= 18", condition = "status = 'active'" },
                  index = 0,
                }],
              }],
            }"#,
            "ConditionalSplit with both predicate aliases should fail",
        ),
        "only one of params.where_clause or params.condition",
    );
}
