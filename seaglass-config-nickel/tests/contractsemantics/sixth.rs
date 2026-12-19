#[test]
fn strict_pipeline_mode_rejects_empty_join_suffix() {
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
                      left_on = "[\"id\"]",
                      right_on = "[\"id\"]",
                      suffix = "",
                    },
                    index = 0,
                  }],
                },
              ],
            }"#,
            "empty Join suffix should fail",
        ),
        "params.suffix must be non-empty",
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"
    )
)]
fn strict_pipeline_mode_accepts_cross_join_without_key_lists() {
    let value: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str(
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
                params = { join_type = "cross" },
                index = 0,
              }],
            },
          ],
        }"#,
    )
    .must("cross Join should not require key lists");

    assert_eq!(value["pipeline"][1]["transformations"][0]["type"], "Join");
}

#[test]
fn strict_pipeline_mode_rejects_cross_join_key_lists() {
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
                      join_type = "cross",
                      left_on = "[\"id\"]",
                      right_on = "[\"id\"]",
                    },
                    index = 0,
                  }],
                },
              ],
            }"#,
            "cross Join key lists should fail",
        ),
        "must omit left_on/right_on",
    );
}

#[test]
fn strict_pipeline_mode_rejects_cross_join_half_key_pair() {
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
                    params = { join_type = "cross", left_on = "[\"id\"]" },
                    index = 0,
                  }],
                },
              ],
            }"#,
            "cross Join must reject a lone left key list",
        ),
        "must omit left_on/right_on",
    );
}

#[test]
fn strict_pipeline_mode_rejects_join_source_without_enabled_join() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{
              version = "0.1.0",
              pipeline = [
                { id = "node-a", name = "A" },
                { id = "node-b", name = "B", join_source = "node-a" },
              ],
            }"#,
            "join_source without enabled Join should fail",
        ),
        "no enabled Join transformation",
    );
}

#[test]
fn strict_pipeline_mode_rejects_join_mixed_with_enabled_transform() {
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
                  transformations = [
                    { "type" = "Join", index = 0 },
                    { "type" = "UpperCase", column = "name", index = 1 },
                  ],
                },
              ],
            }"#,
            "Join mixed with enabled transform should fail",
        ),
        "mixed with other enabled transforms",
    );
}

#[test]
fn strict_mapping_contract_rejects_malformed_source_field() {
    assert_contract_error_mentions(
        seaglass_config_nickel::evaluator::evaluate_mapping_strict_str::<serde_json::Value>(
            r#"{
              metadata = { name = "bad", version = "0.1.0" },
              source = { format = "csv" },
              target = { format = "parquet" },
              mappings = [{ source_field = ["name", 42], target_field = "target", transformation_type = "RenameColumn" }],
            }"#,
        )
        .must_err("mixed source arrays must fail"),
        "expected a string",
    );
}
