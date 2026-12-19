#[test]
fn generic_typed_file_failures_omit_credential_bearing_path_labels() {
    let secret = "violet-anvil";
    let directory = tempfile::tempdir().must("isolated generic contract files");
    let sensitive_path = directory.path().join("bEaReR violet-anvil.ncl");
    std::fs::write(&sensitive_path, "1.5").must("write invalid generic contract value");

    for error in
        [
            seaglass_config_nickel::evaluator::evaluate_file_with_contract::<serde_json::Value>(
                seaglass_config_nickel::evaluator::ContractFile {
                    path: &sensitive_path,
                    contract: seaglass_config_nickel::contracts::COMMON,
                    type_name: "PositiveInteger",
                },
            )
            .must_err("generic contract must reject fractional integer"),
            seaglass_config_nickel::evaluator::evaluate_file_with_contract_and_paths::<
                serde_json::Value,
            >(seaglass_config_nickel::evaluator::ContractFileWithPaths {
                path: &sensitive_path,
                contract: seaglass_config_nickel::contracts::COMMON,
                type_name: "PositiveInteger",
                import_paths: &[],
            })
            .must_err("generic contract with paths must reject fractional integer"),
            seaglass_config_nickel::evaluate_theme_file::<serde_json::Value>(&sensitive_path)
                .must_err("theme contract must reject fractional integer"),
        ]
    {
        let diagnostic = error.diagnostic();
        assert!(!format!("{error:?} {error}").contains(secret), "{error}");
        assert!(!diagnostic.safe_message.contains(secret), "{diagnostic:?}");
        assert!(!diagnostic
            .source_label
            .as_deref()
            .unwrap_or_default()
            .contains(secret));
    }

    let ordinary_path = directory.path().join("invalid-contract.ncl");
    std::fs::write(&ordinary_path, "1.5").must("write ordinary invalid contract value");
    let ordinary_error = seaglass_config_nickel::evaluator::evaluate_file_with_contract::<
        serde_json::Value,
    >(seaglass_config_nickel::evaluator::ContractFile {
        path: &ordinary_path,
        contract: seaglass_config_nickel::contracts::COMMON,
        type_name: "PositiveInteger",
    })
    .must_err("ordinary invalid contract must fail");
    let ordinary_label = ordinary_path.display().to_string();
    assert_eq!(
        ordinary_error.diagnostic().source_label.as_deref(),
        Some(ordinary_label.as_str())
    );
}

#[test]
fn generic_typed_projections_do_not_echo_authored_values() {
    let secret = "violet-anvil";
    let source = r#""violet-anvil""#;
    let text_error = seaglass_config_nickel::evaluator::evaluate_with_contract::<u64>(
        seaglass_config_nickel::evaluator::ContractSource {
            source,
            contract: seaglass_config_nickel::contracts::COMMON,
            type_name: "NonEmpty",
        },
    )
    .must_err("typed integer projection must reject string");
    let directory = tempfile::tempdir().must("isolated generic typed projection");
    let path = directory.path().join("source.ncl");
    std::fs::write(&path, source).must("write valid non-empty string");
    let file_error = seaglass_config_nickel::evaluator::evaluate_file_with_contract::<u64>(
        seaglass_config_nickel::evaluator::ContractFile {
            path: &path,
            contract: seaglass_config_nickel::contracts::COMMON,
            type_name: "NonEmpty",
        },
    )
    .must_err("typed file integer projection must reject string");

    for error in [text_error, file_error] {
        assert_eq!(
            error.diagnostic().category,
            seaglass_config_nickel::NickelErrorCategory::Deserialization
        );
        assert!(!format!("{error:?} {error}").contains(secret), "{error}");
        assert!(!error.diagnostic().safe_message.contains(secret));
    }
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"
    )
)]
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
}

#[test]
fn strict_pipeline_accepts_unsorted_tied_transforms_when_split_is_effectively_last() {
    let source = |split_index, first_index, second_index| {
        format!(
            r#"{{
          version = "0.1.0",
          pipeline = [{{
            id = "node-a",
            name = "A",
            transformations = [
              {{ "type" = "ConditionalSplit", column = "*", index = {split_index}, params = {{ where_clause = "quantity > 0" }} }},
              {{ "type" = "Multiply", column = "quantity", index = {first_index}, params = {{ value = "2" }} }},
              {{ "type" = "Add", column = "quantity", index = {second_index}, params = {{ value = "3" }} }},
            ],
          }}],
        }}"#
        )
    };
    let accepted = seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(
        &source(10, 0, 0),
    );
    assert!(
        accepted.is_ok(),
        "indexed split after tied transforms must pass: {accepted:?}"
    );
    let rejected = seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(
        &source(0, 10, 10),
    );
    assert!(
        matches!(
            rejected,
            Err(seaglass_config_nickel::NickelError::ContractViolation { .. })
        ),
        "indexed split before transforms must fail strict validation: {rejected:?}"
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test fixture construction depends on non-const external or harness APIs"
    )
)]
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

#[test]
fn strict_pipeline_bounds_typed_u32_execution_and_validation_fields() {
    for field in ["batch_size_rows", "memory_limit_mb", "timeout_secs"] {
        for (number, accepted) in [
            ("1", true),
            ("4294967295", true),
            ("0", false),
            ("4294967296", false),
        ] {
            let source = format!(
                r#"{{ version = "0.1.0", pipeline = [], execution = {{ {field} = {number} }} }}"#
            );
            let result =
                seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(&source);
            assert_eq!(
                result.is_ok(),
                accepted,
                "{field}={number} must match its positive u32 runtime field: {result:?}"
            );
        }
    }
    for field in ["max_errors_count", "max_warnings_count"] {
        for (number, accepted) in [("0", true), ("4294967295", true), ("4294967296", false)] {
            let source = format!(
                r#"{{ version = "0.1.0", pipeline = [], validation = {{ {field} = {number} }} }}"#
            );
            let result =
                seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(&source);
            assert_eq!(
                result.is_ok(),
                accepted,
                "{field}={number} must match its nonnegative u32 runtime field: {result:?}"
            );
        }
    }
}
