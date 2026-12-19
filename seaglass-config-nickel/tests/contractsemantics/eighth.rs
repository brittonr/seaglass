#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"
    )
)]
fn strict_pipeline_mode_rejects_noncanonical_parser_aliases() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1", pipeline = [{ id = "node-a", name = "A" }] }"#,
            "two-part semver alias should fail in strict authored mode",
        ),
        "semantic version",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", io = { input_format = "xlsx" }, pipeline = [{ id = "node-a", name = "A" }] }"#,
            "file extension alias should fail in strict authored mode",
        ),
        "expected one of",
    );
    assert!(matches!(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", input_source = "Original" }] }"#,
            "legacy input-source spelling should fail in strict authored mode",
        ),
        seaglass_config_nickel::NickelError::ContractViolation { .. }
    ));
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", transformations = [{ "type" = "Trim", column = "name", output_mode = "NewColumn", index = 0 }] }] }"#,
            "uppercase output-mode alias should fail in strict authored mode",
        ),
        "replace, newcolumn",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", validations = [{ name = "mode", error_message = "bad", mode = "WARN", index = 0 }] }] }"#,
            "uppercase validation-mode alias should fail in strict authored mode",
        ),
        "expected one of",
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
                    params = { join_type = "CROSS" },
                    index = 0,
                  }],
                },
              ],
            }"#,
            "uppercase join-type alias should fail in strict authored mode",
        ),
        "params.join_type",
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
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::function_length,
        reason = "table-driven negative matrix keeps fixture setup and aggregate oracle together"
    )
)]
fn strict_pipeline_mode_rejects_malformed_integer_and_nested_values() {
    strict_pipeline_error(
        r#"{ version = "0.1.0", execution = { batch_size_rows = 1.5 }, pipeline = [{ id = "node-a", name = "A" }] }"#,
        "fractional batch size should fail",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", position = { x = "left", y = 20 } }] }"#,
            "malformed position should fail",
        ),
        "Number",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", io = { delimiter = ",," }, pipeline = [{ id = "node-a", name = "A" }] }"#,
            "multi-character delimiter should fail",
        ),
        "single-character delimiter",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", validations = [{ name = "color", error_message = "bad", color = "red", index = 0 }] }] }"#,
            "bad validation color should fail",
        ),
        "#RRGGBB",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", validations = [{ name = "tags", error_message = "bad", tags = ["quality", "quality"], index = 0 }] }] }"#,
            "duplicate validation tags should fail",
        ),
        "duplicates tag",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", validations = [{ name = "quality", error_message = "first", index = 0 }, { name = "quality", error_message = "second", index = 1 }] }] }"#,
            "duplicate validation names should fail",
        ),
        "duplicates validation name",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", transformations = [{ "type" = "Bad Transform", column = "name", index = 0 }] }] }"#,
            "unsupported transform name whitespace should fail",
        ),
        "whitespace",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", transformations = [{ "type" = "Trim", column = "name", output_mode = { customcolumn = "" }, index = 0 }] }] }"#,
            "empty custom output column should fail",
        ),
        "non-empty",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", transformations = [{ "type" = "Trim", column = "name", validate = { pattern = ["not", "a", "string"] }, index = 0 }] }] }"#,
            "malformed transformation validation should fail",
        ),
        "String",
    );
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", transformations = [{ "type" = "Trim", column = "name", index = 4294967296 }] }] }"#,
            "out-of-range u32 index should fail",
        ),
        "u32",
    );
}

#[test]
fn strict_mapping_contract_accepts_authored_fixtures_and_rejects_unknown_fields() {
    let root = project_root();
    let first =
        seaglass_config_nickel::evaluator::evaluate_mapping_strict_file::<serde_json::Value>(
            &root.join("examples/mappings/customer_mapping.ncl"),
        )
        .must("authored mapping fixture should pass strict mode");
    let second =
        seaglass_config_nickel::evaluator::evaluate_mapping_strict_file::<serde_json::Value>(
            &root.join("examples/mappings/customer_mapping_v2.ncl"),
        )
        .must("second authored mapping fixture should pass strict mode");
    assert!(first["mappings"].is_array());
    assert!(second["mappings"].is_array());

    let unknown_field = r#"{
      metadata = { name = "strict", version = "0.1.0" },
      source = { format = "csv", options = { untyped = ["legacy"] } },
      target = { format = "parquet" },
      mappings = [{ source_field = "name", target_field = "name", transformation_type = "RenameColumn" }],
    }"#;
    assert_contract_error_mentions(
        seaglass_config_nickel::evaluator::evaluate_mapping_strict_str::<serde_json::Value>(
            unknown_field,
        )
        .must_err("strict mapping must reject unknown endpoint options"),
        "extra field",
    );
}

#[test]
fn strict_pipeline_mode_accepts_the_arrow_file_format_on_native_builds() {
    // Arrow IPC is a real native file format; the web build refuses it at read
    // and write time, so the contract accepts the name on both platforms.
    for io in [
        r#"{ input_format = "arrow" }"#,
        r#"{ output_format = "arrow" }"#,
    ] {
        let source = format!(
            r#"{{ version = "0.1.0", io = {io}, pipeline = [{{ id = "node-a", name = "A" }}] }}"#
        );
        seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str::<serde_json::Value>(
            &source,
        )
        .must("arrow is an accepted file format");
    }
}

#[test]
fn validation_config_accepts_the_rejected_rows_settings() {
    for (settings, expected_mode) in [
        (
            r#"{ rejected_output = "rejects.csv" }"#,
            serde_json::Value::Null,
        ),
        (
            r#"{ rejected_output = "rejects.csv", on_failure = "split" }"#,
            serde_json::json!("split"),
        ),
    ] {
        let source = format!(
            r#"{{ version = "0.1.0", validation = {settings}, pipeline = [{{ id = "node-a", name = "A" }}] }}"#
        );
        let value: serde_json::Value =
            seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str(&source)
                .must("rejected-rows settings load");
        assert_eq!(value["validation"]["rejected_output"], "rejects.csv");
        assert_eq!(value["validation"]["on_failure"], expected_mode);
    }
}

#[test]
fn validation_config_refuses_an_unknown_on_failure_mode() {
    let source = r#"{ version = "0.1.0", validation = { on_failure = "drop" }, pipeline = [{ id = "node-a", name = "A" }] }"#;
    assert_contract_error_mentions(
        strict_pipeline_error(source, "unknown on_failure modes must be refused"),
        "expected one of: keep, split",
    );
}
