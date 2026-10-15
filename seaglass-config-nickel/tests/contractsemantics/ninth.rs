#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::function_length, reason = "table-driven negative matrix keeps fixture setup and aggregate oracle together"))]
fn strict_mapping_contract_rejects_malformed_shape_and_semantics() {
    assert_contract_error_mentions(
        seaglass_config_nickel::evaluator::evaluate_mapping_strict_str::<serde_json::Value>(
            r#"{
              source = { format = "csv" },
              target = { format = "parquet" },
              mappings = [{ source_field = "name", target_field = "target", transformation_type = "RenameColumn" }],
            }"#,
        )
        .must_err("missing metadata must fail"),
        "missing definition",
    );
    assert_contract_error_mentions(
        seaglass_config_nickel::evaluator::evaluate_mapping_strict_str::<serde_json::Value>(
            r#"{
              metadata = { name = "bad", version = "0.1.0" },
              source = { format = "csv" },
              target = { format = "parquet" },
              mappings = [],
            }"#,
        )
        .must_err("empty mappings must fail"),
        "non-empty array",
    );
    assert_contract_error_mentions(
        seaglass_config_nickel::evaluator::evaluate_mapping_strict_str::<serde_json::Value>(
            r#"{
              metadata = { name = "bad", version = "0.1.0" },
              source = { format = "csv" },
              target = { format = "parquet" },
              mappings = [{ source_field = [], target_field = "target", transformation_type = "RenameColumn" }],
            }"#,
        )
        .must_err("empty source arrays must fail"),
        "source_field array",
    );
    assert_contract_error_mentions(
        seaglass_config_nickel::evaluator::evaluate_mapping_strict_str::<serde_json::Value>(
            r#"{
              metadata = { name = "bad", version = "0.1.0" },
              source = { format = "csv", options = { unknown = "value" } },
              target = { format = "parquet" },
              mappings = [{ source_field = "name", target_field = "target", transformation_type = "RenameColumn" }],
            }"#,
        )
        .must_err("unsupported endpoint options must fail"),
        "extra field",
    );
    assert_contract_error_mentions(
        seaglass_config_nickel::evaluator::evaluate_mapping_strict_str::<serde_json::Value>(
            r#"{
              metadata = { name = "bad", version = "0.1.0" },
              source = { format = "csv" },
              target = { format = "parquet" },
              mappings = [{ source_field = "name", target_field = "target", transformation_type = "RenameColumn", params = { legacy = ["bad"] } }],
            }"#,
        )
        .must_err("malformed mapping params must fail"),
        "extra field",
    );
    assert_contract_error_mentions(
        seaglass_config_nickel::evaluator::evaluate_mapping_strict_str::<serde_json::Value>(
            r#"{
              metadata = { name = "bad", version = "0.1.0" },
              source = { format = "txt" },
              target = { format = "parquet" },
              mappings = [{ source_field = "name", target_field = "target", transformation_type = "RenameColumn" }],
            }"#,
        )
        .must_err("unsupported file formats must fail"),
        "expected one of",
    );
    assert_contract_error_mentions(
        seaglass_config_nickel::evaluator::evaluate_mapping_strict_str::<serde_json::Value>(
            r#"{
              metadata = { name = "bad", version = "0.1.0" },
              source = { format = "csv" },
              target = { format = "parquet" },
              mappings = [
                { source_field = "name", target_field = "target", transformation_type = "Split", params = { delimiter = " " }, where_clause = "   " },
                { source_field = "other", target_field = "target", transformation_type = "RenameColumn", params = { delimiter = " " } }
              ],
              validation = { validation_rules = [{ field = "missing", rule = "regex" }] },
            }"#,
        )
        .must_err("semantic mapping invariants must fail"),
        "duplicates target field",
    );
}

#[test]
fn compatibility_mapping_contract_retains_legacy_malformed_source_field_checks() {
    assert_contract_error_mentions(
        seaglass_config_nickel::evaluator::evaluate_mapping_str::<serde_json::Value>(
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
    seaglass_config_nickel::evaluator::evaluate_mapping_file::<serde_json::Value>(&project_root().join("examples/mappings/customer_mapping.ncl"))
        .must("compatibility mapping path should still accept legacy authored fixture shape");
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::function_length, reason = "table-driven negative matrix keeps fixture setup and aggregate oracle together"))]
fn config_contracts_accept_defaults_and_reject_malformed_values() {
    let root = project_root().join("seaglass-config-nickel/src/configs");
    contract_file_accepts(
        &root.join("palette.ncl"),
        seaglass_config_nickel::contracts::PALETTE_CONFIG,
        "PaletteConfig",
    );
    contract_file_accepts(
        &root.join("colors.ncl"),
        seaglass_config_nickel::contracts::COLORS_CONFIG,
        "ColorsConfig",
    );
    contract_file_accepts(
        &root.join("dimensions.ncl"),
        seaglass_config_nickel::contracts::DIMENSIONS_CONFIG,
        "DimensionsConfig",
    );
    contract_file_accepts(
        &root.join("regex_patterns.ncl"),
        seaglass_config_nickel::contracts::REGEX_PATTERNS_CONFIG,
        "RegexPatternsConfig",
    );
    contract_file_accepts(
        &root.join("keybindings.ncl"),
        seaglass_config_nickel::contracts::KEYBINDINGS,
        "KeyBindings",
    );
    contract_file_accepts(
        &root.join("config_defaults.ncl"),
        seaglass_config_nickel::contracts::CONFIG_DEFAULTS_CONFIG,
        "ConfigDefaultsConfig",
    );

    assert_contract_error_mentions(
        contract_rejects(
            r##"{ brand = { primary = "orange", primary_dark = "#000000", primary_light = "#111111", primary_rgb = "255, 102, 0", highlight = "#222222", accent = "#333333", accent_rgb = "1, 2, 3" }, semantic = { success = "#000000", warning = "#111111", error = "#222222", error_dark = "#333333" }, retro = { pink = "#444444", green = "#555555", blue = "#666666", purple = "#777777" } }"##,
            seaglass_config_nickel::contracts::PALETTE_CONFIG,
            "PaletteConfig",
        ),
        "#RRGGBB",
    );
    assert_contract_error_mentions(
        contract_rejects(
            r#"{ name = "Bad", pattern = 42, description = "bad", category = "Text" }"#,
            seaglass_config_nickel::contracts::REGEX_PATTERNS_CONFIG,
            "RegexPattern",
        ),
        "regex string",
    );
    assert_contract_error_mentions(
        contract_rejects(
            r#"{ small_width = "wide", medium_width = "600px", large_width = "800px", min_height = "200px", max_height = "90vh" }"#,
            seaglass_config_nickel::contracts::DIMENSIONS_CONFIG,
            "ModalDimensions",
        ),
        "CSS length",
    );
    assert_contract_error_mentions(
        contract_rejects(
            r#"{ dropdown = 100, modal_backdrop = 90, modal = 201, tooltip = 300, toast = 400 }"#,
            seaglass_config_nickel::contracts::DIMENSIONS_CONFIG,
            "ZLayerDimensions",
        ),
        "z layers",
    );
    assert_contract_error_mentions(
        contract_rejects(
            r#"{ move_up = ["Ctrl+😃"], move_down = ["ArrowDown"], move_left = ["ArrowLeft"], move_right = ["ArrowRight"], move_to_start = ["Home"], move_to_end = ["End"], page_up = ["PageUp"], page_down = ["PageDown"], select_cell = ["Enter"], select_column = ["Ctrl+Space"], select_row = ["Shift+Space"], escape_selection = ["Escape"], select_all = ["Ctrl+a"], add_to_selection = ["Ctrl+Enter"], range_selection = ["Shift+Enter"], enter_visual_mode = ["v"], exit_visual_mode = ["Escape"], select_line = ["x"], extend_line_below = ["Shift+x"], select_column_helix = ["Alt+x"], select_word = ["w"], extend_word = ["Shift+w"], goto_line_start = ["Home"], goto_line_end = ["End"] }"#,
            seaglass_config_nickel::contracts::KEYBINDINGS,
            "TableNavigation",
        ),
        "keybinding chord",
    );
}
