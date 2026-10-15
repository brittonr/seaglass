#[test]
fn strict_pipeline_mode_rejects_non_string_join_suffix() {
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
                      suffix = 1,
                    },
                    index = 0,
                  }],
                },
              ],
            }"#,
            "invalid Join suffix should fail",
        ),
        "params.suffix",
    );
}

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
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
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
fn compatibility_pipeline_mode_preserves_legacy_fixture_shape() {
    let value: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_str(COMPATIBILITY_PIPELINE_WITH_LEGACY_EXTRA_FIELD)
        .must("compatibility pipeline mode should remain permissive");

    assert_eq!(value["version"], "legacy");
}

#[test]
fn explicit_pipeline_mode_selector_distinguishes_strict_and_compatibility() {
    let strict: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_with_mode_str(seaglass_config_nickel::evaluator::PipelineContractSource {
        source: VALID_STRICT_PIPELINE,
        mode: seaglass_config_nickel::evaluator::PipelineContractMode::StrictAuthored,
    })
    .must("strict authored mode should accept valid authored pipeline");
    let compatibility: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_with_mode_str(seaglass_config_nickel::evaluator::PipelineContractSource {
        source: COMPATIBILITY_PIPELINE_WITH_LEGACY_EXTRA_FIELD,
        mode: seaglass_config_nickel::evaluator::PipelineContractMode::CompatibilityImport,
    })
    .must("explicit compatibility import mode should accept legacy fixture");
    let strict_error = seaglass_config_nickel::evaluator::evaluate_pipeline_with_mode_str::<serde_json::Value>(seaglass_config_nickel::evaluator::PipelineContractSource {
        source: COMPATIBILITY_PIPELINE_WITH_LEGACY_EXTRA_FIELD,
        mode: seaglass_config_nickel::evaluator::PipelineContractMode::StrictAuthored,
    })
    .must_err("strict mode should reject legacy compatibility fixture");

    assert_eq!(strict["version"], "0.1.0");
    assert_eq!(compatibility["version"], "legacy");
    assert!(matches!(
        strict_error,
        seaglass_config_nickel::NickelError::ContractViolation { .. } | seaglass_config_nickel::NickelError::Evaluation { .. }
    ));
    assert!(
        seaglass_config_nickel::evaluator::pipeline_contract_mode_diagnostic(seaglass_config_nickel::evaluator::PipelineContractMode::StrictAuthored)
            .contains("PipelineStrict")
    );
    assert!(
        seaglass_config_nickel::evaluator::pipeline_contract_mode_diagnostic(seaglass_config_nickel::evaluator::PipelineContractMode::CompatibilityImport)
            .contains("compatibility")
    );
}
