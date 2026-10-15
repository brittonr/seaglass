#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use seaglass_config_nickel::contracts as canonical_contracts;
use seaglass_nickel::contracts as facade_contracts;
use seaglass_nickel::{
    evaluate_keybindings_str, evaluate_mapping_str, evaluate_pipeline_str, evaluate_theme_str,
};
use serde_json::Value;
use std::path::PathBuf;

const EXPECTED_STALE_FAILURE_COUNT: usize = 1;

struct ContractDerivation<'a> {
    name: &'static str,
    facade: &'a str,
    canonical: &'a str,
}

fn contract_derivations() -> Vec<ContractDerivation<'static>> {
    vec![
        ContractDerivation {
            name: "app_config.ncl",
            facade: facade_contracts::APP_CONFIG,
            canonical: canonical_contracts::APP_CONFIG,
        },
        ContractDerivation {
            name: "colors_config.ncl",
            facade: facade_contracts::COLORS_CONFIG,
            canonical: canonical_contracts::COLORS_CONFIG,
        },
        ContractDerivation {
            name: "common.ncl",
            facade: facade_contracts::COMMON,
            canonical: canonical_contracts::COMMON,
        },
        ContractDerivation {
            name: "config_defaults_config.ncl",
            facade: facade_contracts::CONFIG_DEFAULTS_CONFIG,
            canonical: canonical_contracts::CONFIG_DEFAULTS_CONFIG,
        },
        ContractDerivation {
            name: "data_constants_config.ncl",
            facade: facade_contracts::DATA_CONSTANTS_CONFIG,
            canonical: canonical_contracts::DATA_CONSTANTS_CONFIG,
        },
        ContractDerivation {
            name: "dimensions_config.ncl",
            facade: facade_contracts::DIMENSIONS_CONFIG,
            canonical: canonical_contracts::DIMENSIONS_CONFIG,
        },
        ContractDerivation {
            name: "error_messages_config.ncl",
            facade: facade_contracts::ERROR_MESSAGES_CONFIG,
            canonical: canonical_contracts::ERROR_MESSAGES_CONFIG,
        },
        ContractDerivation {
            name: "io_config.ncl",
            facade: facade_contracts::IO_CONFIG,
            canonical: canonical_contracts::IO_CONFIG,
        },
        ContractDerivation {
            name: "keybindings.ncl",
            facade: facade_contracts::KEYBINDINGS,
            canonical: canonical_contracts::KEYBINDINGS,
        },
        ContractDerivation {
            name: "mapping.ncl",
            facade: facade_contracts::MAPPING,
            canonical: canonical_contracts::MAPPING,
        },
        ContractDerivation {
            name: "palette_config.ncl",
            facade: facade_contracts::PALETTE_CONFIG,
            canonical: canonical_contracts::PALETTE_CONFIG,
        },
        ContractDerivation {
            name: "pipeline.ncl",
            facade: facade_contracts::PIPELINE,
            canonical: canonical_contracts::PIPELINE,
        },
        ContractDerivation {
            name: "regex_patterns_config.ncl",
            facade: facade_contracts::REGEX_PATTERNS_CONFIG,
            canonical: canonical_contracts::REGEX_PATTERNS_CONFIG,
        },
        ContractDerivation {
            name: "spacing_config.ncl",
            facade: facade_contracts::SPACING_CONFIG,
            canonical: canonical_contracts::SPACING_CONFIG,
        },
        ContractDerivation {
            name: "theme.ncl",
            facade: facade_contracts::THEME,
            canonical: canonical_contracts::THEME,
        },
        ContractDerivation {
            name: "transformation.ncl",
            facade: facade_contracts::TRANSFORMATION,
            canonical: canonical_contracts::TRANSFORMATION,
        },
        ContractDerivation {
            name: "ui_constants_config.ncl",
            facade: facade_contracts::UI_CONSTANTS_CONFIG,
            canonical: canonical_contracts::UI_CONSTANTS_CONFIG,
        },
    ]
}

fn derivation_failures(derivations: &[ContractDerivation<'_>]) -> Vec<String> {
    let mut failures = Vec::with_capacity(derivations.len());
    for derivation in derivations {
        if derivation.facade != derivation.canonical {
            failures.push(format!(
                "facade contract {} is not delegated to canonical owner",
                derivation.name
            ));
        }
    }
    failures
}

fn facade_contract_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/contracts")
}

#[test]
fn facade_contracts_delegate_to_canonical_config_owner() {
    let derivations = contract_derivations();
    let failures = derivation_failures(&derivations);

    assert!(
        failures.is_empty(),
        "facade contract delegation failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn stale_facade_artifact_guard_reports_mismatched_contracts() {
    let stale = [ContractDerivation {
        name: "pipeline.ncl",
        facade: "stale facade copy",
        canonical: "canonical owner source",
    }];
    let failures = derivation_failures(&stale);

    assert_eq!(failures.len(), EXPECTED_STALE_FAILURE_COUNT);
    assert!(failures[0].contains("pipeline.ncl"));
    assert!(failures[0].contains("canonical owner"));
}

#[test]
fn facade_contract_directory_contains_no_editable_mirrors() {
    let dir = facade_contract_dir();

    assert!(
        !dir.exists(),
        "seaglass-nickel/src/contracts should not contain hand-maintained .ncl mirrors; edit seaglass-config-nickel/src/contracts instead"
    );
}

#[test]
fn facade_typed_evaluators_route_through_config_owner_contracts() {
    let pipeline: Value = evaluate_pipeline_str(
        r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "Node", transformations = [{ "type" = "Trim", column = "name" }] }] }"#,
    )
    .expect("facade pipeline evaluator should route through owner");
    let mapping: Value = evaluate_mapping_str(
        r#"{ metadata = { name = "Map", version = "0.1.0" }, source = { format = "csv" }, target = { format = "parquet" }, mappings = [{ source_field = "name", target_field = "name", transformation_type = "RenameColumn" }] }"#,
    )
    .expect("facade mapping evaluator should route through owner");
    let theme: Value = evaluate_theme_str(
        r##"{ themes = [{ name = "Dark", colors = { primary = "#000000", secondary = "#111111", background = "#222222", text = "#ffffff", border = "#333333", shadow = "#444444", highlight = "#555555", apply_button = "#666666", apply_button_text = "#777777", selected_row = "#888888", selected_column = "#999999" } }] }"##,
    )
    .expect("facade theme evaluator should route through owner");
    let keybindings: Value = evaluate_keybindings_str(
        r#"{ table_navigation = { move_up = ["ArrowUp"], move_down = ["ArrowDown"], move_left = ["ArrowLeft"], move_right = ["ArrowRight"], move_to_start = ["Home"], move_to_end = ["End"], page_up = ["PageUp"], page_down = ["PageDown"], select_cell = ["Enter"], select_column = ["Ctrl+Space"], select_row = ["Shift+Space"], escape_selection = ["Escape"], select_all = ["Ctrl+a"], add_to_selection = ["Ctrl+Enter"], range_selection = ["Shift+Enter"], enter_visual_mode = ["v"], exit_visual_mode = ["Escape"], select_line = ["x"], extend_line_below = ["Shift+x"], select_column_helix = ["Alt+x"], select_word = ["w"], extend_word = ["Shift+w"], goto_line_start = ["Home"], goto_line_end = ["End"] }, header_navigation = { move_left = ["ArrowLeft"], move_right = ["ArrowRight"], toggle_sort = ["s"], show_type_menu = ["t"], select_column = ["Enter"] }, search_navigation = { open_search = ["Ctrl+f"], close_search = ["Escape"], next_result = ["Enter"], previous_result = ["Shift+Enter"], clear_search = ["Ctrl+l"] }, shortcuts = {} }"#,
    )
    .expect("facade keybindings evaluator should route through owner");

    assert_eq!(pipeline["pipeline"][0]["id"], "node-a");
    assert_eq!(mapping["metadata"]["name"], "Map");
    assert_eq!(theme["themes"][0]["name"], "Dark");
    assert_eq!(keybindings["table_navigation"]["move_up"][0], "ArrowUp");
}
