#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
---

//! Focused guard for the selected SQL autocomplete engine/web-adapter boundary.

use std::fs;
use std::process::ExitCode;

const ENGINE_PATHS: &[&str] = &[
    "seaglass-sql/src/autocomplete/mod.rs",
    "seaglass-sql/src/autocomplete/types.rs",
    "seaglass-sql/src/autocomplete/lexer.rs",
    "seaglass-sql/src/autocomplete/analysis.rs",
    "seaglass-sql/src/autocomplete/completion.rs",
    "seaglass-sql/src/autocomplete/cursor.rs",
    "seaglass-sql/src/autocomplete/options.rs",
];
const ENGINE_FORBIDDEN_MARKERS: &[&str] = &[
    "dioxus",
    "web_sys",
    "wasm_bindgen",
    "crate::services::",
    "seaglass_web",
    "seaglass-web",
    "EventHandler",
    "Signal<",
];

const WEB_SERVICE_PATH: &str = "seaglass-web/src/services/sql_service.rs";
const COMPONENT_PATH: &str = "seaglass-web/src/components/sql_autocomplete/mod.rs";
const HANDLERS_PATH: &str = "seaglass-web/src/components/sql_autocomplete/handlers.rs";

const SERVICE_REQUIRED_MARKERS: &[&str] = &[
    "SqlAutocompleteEditorFacts",
    "SqlAutocompleteSelectionFacts",
    "SqlAutocompleteAdapterError",
    "AutocompleteRequest",
    "generate_suggestions_for_request",
];
const COMPONENT_REQUIRED_MARKERS: &[&str] = &[
    "generate_editor_suggestions",
    "SqlAutocompleteEditorFacts",
];
const COMPONENT_FORBIDDEN_MARKERS: &[&str] = &["parse_sql_context", "generate_suggestions("];
const HANDLERS_REQUIRED_MARKERS: &[&str] = &[
    "apply_editor_suggestion",
    "SqlAutocompleteSelectionFacts",
];
const HANDLERS_FORBIDDEN_MARKERS: &[&str] = &["parse_sql_context", "apply_suggestion_to_input("];

fn main() -> ExitCode {
    match audit_boundary() {
        Ok(()) => {
            println!("PASS sql autocomplete engine/web-adapter boundary guard");
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for error in errors {
                eprintln!("{error}");
            }
            ExitCode::FAILURE
        }
    }
}

fn audit_boundary() -> Result<(), Vec<String>> {
    let mut errors = Vec::new();

    for path in ENGINE_PATHS {
        if let Some(content) = read_file(path, &mut errors) {
            assert_no_markers(path, &content, ENGINE_FORBIDDEN_MARKERS, &mut errors);
        }
    }

    if let Some(content) = read_file(WEB_SERVICE_PATH, &mut errors) {
        assert_has_markers(
            WEB_SERVICE_PATH,
            &content,
            SERVICE_REQUIRED_MARKERS,
            &mut errors,
        );
    }

    if let Some(content) = read_file(COMPONENT_PATH, &mut errors) {
        assert_has_markers(
            COMPONENT_PATH,
            &content,
            COMPONENT_REQUIRED_MARKERS,
            &mut errors,
        );
        assert_no_markers(
            COMPONENT_PATH,
            &content,
            COMPONENT_FORBIDDEN_MARKERS,
            &mut errors,
        );
    }

    if let Some(content) = read_file(HANDLERS_PATH, &mut errors) {
        assert_has_markers(
            HANDLERS_PATH,
            &content,
            HANDLERS_REQUIRED_MARKERS,
            &mut errors,
        );
        assert_no_markers(
            HANDLERS_PATH,
            &content,
            HANDLERS_FORBIDDEN_MARKERS,
            &mut errors,
        );
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn read_file(path: &str, errors: &mut Vec<String>) -> Option<String> {
    match fs::read_to_string(path) {
        Ok(content) => Some(content),
        Err(error) => {
            errors.push(format!("{path}: failed to read boundary audit input: {error}"));
            None
        }
    }
}

fn assert_has_markers(
    path: &str,
    content: &str,
    required_markers: &[&str],
    errors: &mut Vec<String>,
) {
    for marker in required_markers {
        if !content.contains(marker) {
            errors.push(format!("{path}: missing required boundary marker `{marker}`"));
        }
    }
}

fn assert_no_markers(
    path: &str,
    content: &str,
    forbidden_markers: &[&str],
    errors: &mut Vec<String>,
) {
    for marker in forbidden_markers {
        if content.contains(marker) {
            errors.push(format!("{path}: forbidden boundary marker `{marker}`"));
        }
    }
}
