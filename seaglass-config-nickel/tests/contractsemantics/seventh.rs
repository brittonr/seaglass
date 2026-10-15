#[test]
fn strict_pipeline_error_exposes_structured_mode_contract_summary() {
    let error = strict_pipeline_error(cyclic_pipeline_source(), "strict graph cycles should fail");
    let diagnostic = error.diagnostic();

    assert_eq!(diagnostic.category, seaglass_config_nickel::NickelErrorCategory::ContractViolation);
    assert_eq!(diagnostic.mode.as_deref(), Some("PipelineStrict"));
    assert_eq!(
        diagnostic.contract_family.as_deref(),
        Some("PipelineStrict")
    );
    assert_eq!(diagnostic.type_name.as_deref(), Some("PipelineStrict"));
    assert_eq!(
        diagnostic.source_label.as_deref(),
        Some("authored pipeline source")
    );
    assert_eq!(diagnostic.field_context.as_deref(), Some("pipeline graph"));
    assert!(diagnostic.safe_message.contains("cycle"));
}

#[test]
fn compatibility_pipeline_error_exposes_structured_mode_contract_summary() {
    let error = seaglass_config_nickel::evaluator::evaluate_pipeline_with_mode_str::<serde_json::Value>(seaglass_config_nickel::evaluator::PipelineContractSource {
        source: r#"{ version = "0.1.0", pipeline = "bad" }"#,
        mode: seaglass_config_nickel::evaluator::PipelineContractMode::CompatibilityImport,
    })
    .must_err("compatibility mode should still reject malformed pipeline arrays");
    let diagnostic = error.diagnostic();

    assert_eq!(
        diagnostic.mode.as_deref(),
        Some("PipelineCompatibilityImport")
    );
    assert_eq!(
        diagnostic.contract_family.as_deref(),
        Some("PipelineCompatibilityImport")
    );
    assert_eq!(
        diagnostic.source_label.as_deref(),
        Some("compatibility pipeline source")
    );
    assert_eq!(diagnostic.field_context.as_deref(), Some("pipeline graph"));
    assert!(matches!(
        diagnostic.category,
        seaglass_config_nickel::NickelErrorCategory::ContractViolation | seaglass_config_nickel::NickelErrorCategory::Evaluation
    ));
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
fn strict_pipeline_mode_rejects_malformed_primitives_and_graph_invariants() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "bad", pipeline = [] }"#,
            "strict semver should fail",
        ),
        "semantic version",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "", name = "bad", transformations = [] }] }"#,
            "strict node id should fail",
        ),
        "non-empty",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node/escape", name = "bad", transformations = [] }] }"#,
            "strict unsafe node id should fail",
        ),
        "path separators",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "bad", transformations = [{ "type" = "Trim", column = "name", output_mode = "typo" }] }] }"#,
            "strict output mode should fail",
        ),
        "expected one of",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(cyclic_pipeline_source(), "strict graph cycles should fail"),
        "cycle",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", transformations = [
              { "type" = "Trim", column = "name", index = 1 },
              { "type" = "LowerCase", column = "name", index = 1 },
            ] }] }"#,
            "strict duplicate indices should fail",
        ),
        "duplicated",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", transformations = [
              { "type" = "Trim", column = "name", index = 2 },
              { "type" = "LowerCase", column = "name", index = 1 },
            ] }] }"#,
            "strict out-of-order indices should fail",
        ),
        "must not be less than",
    );
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "test fixture construction depends on non-const external or harness APIs"))]
fn strict_pipeline_mode_accepts_typed_nested_records_and_integer_settings() {
    let value: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str(
        r##"{
          version = "0.1.0",
          io = { delimiter = "," },
          execution = { batch_size_rows = 1, memory_limit_mb = 512, timeout_secs = 30 },
          validation = { max_errors_count = 0, max_warnings_count = 5 },
          pipeline = [{
            id = "node-a",
            name = "Typed node",
            position = { x = 10.5, y = 20 },
            transformations = [{
              "type" = "Trim",
              column = "name",
              validate = { pattern = ".+", message = "required", custom = "value != null" },
              output_mode = { customcolumn = "clean_name" },
              index = 0,
            }],
            validations = [{
              name = "required",
              expression = "name IS NOT NULL",
              error_message = "required",
              mode = "warn",
              color = "#FF5733",
              index = 0,
            }],
          }],
        }"##,
    )
    .must("strict authored pipeline should accept typed nested records");

    assert_eq!(value["io"]["delimiter"], ",");
    assert_eq!(value["pipeline"][0]["position"]["x"], 10.5);
    assert_eq!(
        value["pipeline"][0]["transformations"][0]["output_mode"]["customcolumn"],
        "clean_name"
    );
    assert_eq!(value["pipeline"][0]["validations"][0]["color"], "#FF5733");
}

#[test]
fn strict_pipeline_mode_accepts_canonical_parser_owned_values() {
    let value: serde_json::Value = seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str(
        r##"{
          version = "0.1.0",
          io = { input_format = "csv", output_format = "xml" },
          pipeline = [
            {
              id = "node-a",
              name = "Source",
              input_source = "original",
              transformations = [
                { "type" = "Trim", column = "name", output_mode = "replace", index = 0 },
                { "type" = "UpperCase", column = "name", output_mode = "newcolumn", index = 1 },
                { "type" = "plugin:parser.PluginOwned", params = { value = "custom" }, index = 2 },
                { "type" = "ConditionalSplit", column = "age", params = { where_clause = "age >= 18" }, index = 3 },
              ],
              validations = [
                { name = "strict", error_message = "strict", mode = "strict", index = 0 },
                { name = "warn", error_message = "warn", mode = "warn", index = 1 },
                { name = "collect", error_message = "collect", mode = "collect", index = 2 },
                { name = "skip", error_message = "skip", mode = "skip", index = 3 },
                { name = "fail", error_message = "fail", mode = "fail", index = 4 },
              ],
            },
            {
              id = "node-b",
              name = "Derived",
              input_source = "node-a:unmatched",
            },
          ],
        }"##,
    )
    .must("strict authored pipeline should accept canonical parser-owned values");

    assert_eq!(value["io"]["input_format"], "csv");
    assert_eq!(
        value["pipeline"][0]["transformations"][1]["output_mode"],
        "newcolumn"
    );
    assert_eq!(value["pipeline"][1]["input_source"], "node-a:unmatched");
}
