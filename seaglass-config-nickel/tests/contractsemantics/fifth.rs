#[test]
fn strict_pipeline_mode_rejects_duplicate_conditional_split() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{
                id = "node-a",
                name = "A",
                transformations = [
                  { "type" = "ConditionalSplit", params = { where_clause = "age >= 18" }, index = 0 },
                  { "type" = "ConditionalSplit", params = { condition = "status = 'active'" }, index = 1 },
                ],
              }],
            }"#,
            "duplicate ConditionalSplit should fail",
        ),
        "multiple enabled ConditionalSplit",
    );
}

#[test]
fn strict_pipeline_mode_rejects_conditional_split_before_enabled_transform() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{
                id = "node-a",
                name = "A",
                transformations = [
                  { "type" = "ConditionalSplit", params = { where_clause = "age >= 18" }, index = 0 },
                  { "type" = "UpperCase", column = "name", index = 1 },
                ],
              }],
            }"#,
            "ConditionalSplit before enabled transform should fail",
        ),
        "final enabled transformation",
    );
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
fn strict_pipeline_mode_accepts_filter_predicate_sources() {
    let value: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str(
        r#"{
          version = "0.1.0",
          pipeline = [
            {
              id = "node-a",
              name = "A",
              transformations = [{ "type" = "Filter", where_clause = "age >= 18", index = 0 }],
            },
            {
              id = "node-b",
              name = "B",
              transformations = [{ "type" = "Filter", params = { where_clause = "status = 'active'" }, index = 0 }],
            },
            {
              id = "node-c",
              name = "C",
              transformations = [{ "type" = "Filter", params = { condition = "country = 'US'" }, index = 0 }],
            },
          ],
        }"#,
    )
    .must("strict authored pipeline should accept each Filter predicate source");

    assert_eq!(value["pipeline"][0]["transformations"][0]["type"], "Filter");
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
fn strict_pipeline_mode_rejects_filter_predicate_source_mismatches() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{
                id = "node-a",
                name = "A",
                transformations = [{ "type" = "Filter", index = 0 }],
              }],
            }"#,
            "Filter without predicate should fail",
        ),
        "requires one predicate source",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{
                id = "node-a",
                name = "A",
                transformations = [{
                  "type" = "Filter",
                  where_clause = "age >= 18",
                  params = { condition = "status = 'active'" },
                  index = 0,
                }],
              }],
            }"#,
            "Filter with two predicate sources should fail",
        ),
        "must declare only one of where_clause, params.where_clause, or params.condition",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{
                id = "node-a",
                name = "A",
                transformations = [{ "type" = "Filter", params = { condition = "" }, index = 0 }],
              }],
            }"#,
            "Filter with empty predicate should fail",
        ),
        "predicate source must be non-empty",
    );
}

#[test]
fn strict_pipeline_mode_rejects_join_without_join_source() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [{
                id = "node-a",
                name = "A",
                transformations = [{ "type" = "Join", index = 0 }],
              }],
            }"#,
            "Join without join_source should fail",
        ),
        "enabled Join transformation but no join_source",
    );
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
fn strict_pipeline_mode_rejects_invalid_join_parameters() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [
                { id = "node-a", name = "A" },
                {
                  id = "node-b",
                  name = "B",
                  join_source = "node-a",
                  transformations = [{
                    "type" = "Join",
                    params = {
                      join_type = "sideways",
                      left_on = "[\"id\"]",
                      right_on = "[\"id\", \"tenant\"]",
                    },
                    index = 0,
                  }],
                },
              ],
            }"#,
            "invalid Join params should fail",
        ),
        "params.join_type",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [
                { id = "node-a", name = "A" },
                {
                  id = "node-b",
                  name = "B",
                  join_source = "node-a",
                  transformations = [{
                    "type" = "Join",
                    params = {
                      join_type = "inner",
                      left_on = "[\"id\", \"id\"]",
                      right_on = "[\"id\", \"tenant\"]",
                    },
                    index = 0,
                  }],
                },
              ],
            }"#,
            "duplicate Join keys should fail",
        ),
        "must not repeat column",
    );
}
