#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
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
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "A", input_source = "Original" }] }"#,
            "legacy input-source spelling should fail in strict authored mode",
        ),
        "missing node",
    );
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
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::function_length, reason = "table-driven negative matrix keeps fixture setup and aggregate oracle together"))]
fn strict_pipeline_mode_rejects_malformed_integer_and_nested_values() {
    assert_contract_error_mentions(
        strict_pipeline_error(
            r#"{ version = "0.1.0", execution = { batch_size_rows = 1.5 }, pipeline = [{ id = "node-a", name = "A" }] }"#,
            "fractional batch size should fail",
        ),
        "positive integer",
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
fn strict_mapping_contract_accepts_authored_fixtures_and_mode_selection_is_explicit() {
    let root = project_root();
    seaglass_config_nickel::evaluator::evaluate_mapping_strict_file::<serde_json::Value>(&root.join("examples/mappings/customer_mapping.ncl"))
        .must("authored mapping fixture should pass strict mode");
    seaglass_config_nickel::evaluator::evaluate_mapping_strict_file::<serde_json::Value>(&root.join("examples/mappings/customer_mapping_v2.ncl"))
        .must("second authored mapping fixture should pass strict mode");

    let compatibility_source = r#"{
      metadata = { name = "compat", version = "0.1.0" },
      source = { format = "csv", options = { untyped = ["legacy"] } },
      target = { format = "parquet" },
      mappings = [{ source_field = "name", target_field = "name", transformation_type = "RenameColumn", params = { legacy = ["open"] } }],
      importer_note = "compatibility import only",
    }"#;
    seaglass_config_nickel::evaluator::evaluate_mapping_with_mode_str::<serde_json::Value>(seaglass_config_nickel::evaluator::MappingContractSource {
        source: compatibility_source,
        mode: seaglass_config_nickel::evaluator::MappingContractMode::CompatibilityImport,
    })
    .must("compatibility mode should preserve legacy open mapping shapes");
    assert_contract_error_mentions(
        seaglass_config_nickel::evaluator::evaluate_mapping_with_mode_str::<serde_json::Value>(seaglass_config_nickel::evaluator::MappingContractSource {
            source: compatibility_source,
            mode: seaglass_config_nickel::evaluator::MappingContractMode::StrictAuthored,
        })
        .must_err("strict mode should reject compatibility-only mapping fields"),
        "extra field",
    );
    assert_eq!(
        seaglass_config_nickel::evaluator::mapping_contract_mode_diagnostic(seaglass_config_nickel::evaluator::MappingContractMode::StrictAuthored),
        "strict authored mapping contract selected: MappingStrict"
    );
    assert_eq!(
        seaglass_config_nickel::evaluator::mapping_contract_mode_diagnostic(seaglass_config_nickel::evaluator::MappingContractMode::CompatibilityImport),
        "compatibility import mapping contract selected: MappingDocument"
    );
}
