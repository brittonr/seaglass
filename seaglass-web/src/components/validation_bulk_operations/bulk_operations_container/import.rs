//! Import dialog shell for bulk validation rules.

use dioxus::prelude::*;
use seaglass_ui::components::buttons::{Button, ButtonVariant};
use seaglass_validation_viewmodel::validation_service_types::{
    ImportOptions, ValidationRuleImportService,
};

const FILE_INPUT_ID: &str = "bulk-import-file-input";
const MODAL_STYLE: &str =
    "width: 600px; max-width: 90vw; border: 2px solid var(--color-border-primary);";
const INTRO_STYLE: &str = "color: var(--color-text-secondary); font-size: var(--font-size-sm); margin-bottom: var(--space-lg);";
const ERROR_STYLE: &str =
    "color: var(--color-error); margin-bottom: var(--space-md); font-size: var(--font-size-sm);";
const TEXTAREA_STYLE: &str = "font-family: var(--font-mono); min-height: 150px;";
const STATS_STYLE: &str = "background: var(--color-bg-secondary); padding: var(--space-lg); margin-bottom: var(--space-lg); border: 1px solid var(--color-border-secondary);";
const STATS_TEXT_STYLE: &str =
    "font-size: var(--font-size-sm); color: var(--color-text-secondary);";
const HELP_STYLE: &str = "font-size: var(--font-size-xs); color: var(--color-text-secondary); margin-top: var(--space-xs);";

#[derive(Props, Clone, PartialEq)]
pub(super) struct Props {
    pub current_rules: Vec<super::model::Rule>,
    pub on_load: EventHandler<Vec<super::model::Rule>>,
    pub on_close: EventHandler<()>,
}

struct RunArgs<'a> {
    payload: &'a Signal<String>,
    merge_strategy: &'a Signal<String>,
    current_rules: &'a [super::model::Rule],
    on_load: &'a EventHandler<Vec<super::model::Rule>>,
    error: &'a mut Signal<Option<String>>,
    is_busy: &'a mut Signal<bool>,
}

#[component]
pub(super) fn Dialog(props: Props) -> Element {
    let payload = use_signal(String::new);
    let file_name = use_signal(|| Option::<String>::None);
    let mut error = use_signal(|| Option::<String>::None);
    let merge_strategy = use_signal(|| "merge".to_string());
    let mut is_busy = use_signal(|| false);

    let handle_file_change = move |_| {
        spawn(async move {
            crate::services::wasm_file_reader::read_file_input_text(
                FILE_INPUT_ID,
                file_name,
                payload,
                error,
            );
        });
    };
    let trigger_file_input = move |_| {
        crate::services::wasm_file_reader::trigger_file_input(FILE_INPUT_ID);
    };

    let current_rules = props.current_rules.clone();
    let on_load = props.on_load.clone();
    let run_load = {
        let current_rules = current_rules.clone();
        move |_| {
            run(RunArgs {
                payload: &payload,
                merge_strategy: &merge_strategy,
                current_rules: &current_rules,
                on_load: &on_load,
                error: &mut error,
                is_busy: &mut is_busy,
            });
        }
    };

    rsx! {
        div { class: "modal flex items-center justify-center",
            onclick: move |_| { props.on_close.call(()); },
            div { class: "modal-content",
                style: MODAL_STYLE,
                onclick: move |e| { e.stop_propagation(); },
                h3 { class: "text-xl mb-lg", "Import Validation Rules" }
                p { style: INTRO_STYLE,
                    "Upload a file or paste validation rules in Nickel or JSON format."
                }
                FileSection { file_name, handle_file_change, trigger_file_input }
                TextSection { payload, error }
                MergeStrategy { merge_strategy }
                if !current_rules.is_empty() {
                    Stats { rule_count: current_rules.len() }
                }
                if let Some(err) = error.read().as_ref() {
                    div { style: ERROR_STYLE, "{err}" }
                }
                Actions {
                    is_empty: payload.read().trim().is_empty(),
                    is_busy: *is_busy.read(),
                    on_close: props.on_close,
                    on_load: run_load,
                }
            }
        }
    }
}

fn run(args: RunArgs<'_>) {
    let RunArgs {
        payload,
        merge_strategy,
        current_rules,
        on_load,
        error,
        is_busy,
    } = args;
    let text = payload.read().clone();
    if text.trim().is_empty() {
        error.set(Some(
            "Please provide rules to import (file or paste)".to_string(),
        ));
        return;
    }
    debug_assert_ne!(text.trim().len(), 0);
    debug_assert!(super::model::validate_rules(current_rules));

    is_busy.set(true);
    let service = ValidationRuleImportService::new();
    let options = ImportOptions {
        merge_strategy: super::model::parse_merge_strategy(&merge_strategy.read()),
        validate_compatibility: false,
        skip_invalid: true,
        preserve_ids: true,
        update_existing: true,
        create_backup: false,
    };
    match service.apply_imported_rules(
        &text,
        super::model::detect_import_format(&text),
        &options,
        current_rules,
    ) {
        Ok(merged) => on_load.call(merged),
        Err(parse_error) => {
            error.set(Some(format!("Failed to parse rules: {parse_error}")));
            is_busy.set(false);
        }
    }
}

#[component]
fn FileSection(
    file_name: Signal<Option<String>>,
    handle_file_change: EventHandler<Event<FormData>>,
    trigger_file_input: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        div { class: "form-group mb-md",
            input {
                id: FILE_INPUT_ID,
                r#type: "file",
                accept: ".ncl,.json,.yaml,.yml",
                style: "display: none;",
                onchange: handle_file_change,
            }
            div { class: "flex items-center gap-sm",
                Button { variant: ButtonVariant::Secondary, onclick: trigger_file_input, "Choose File" }
                if let Some(name) = file_name.read().as_ref() {
                    span { style: STATS_TEXT_STYLE, "{name}" }
                }
            }
        }
    }
}

#[component]
fn TextSection(payload: Signal<String>, error: Signal<Option<String>>) -> Element {
    let mut payload = payload;
    let mut error = error;

    rsx! {
        div { class: "form-group mb-md",
            label { class: "form-label", "Or paste rules directly:" }
            textarea {
                class: "form-textarea", style: TEXTAREA_STYLE,
                placeholder: "Paste Nickel or JSON validation rules here...",
                value: "{payload}",
                oninput: move |e| { payload.set(e.value()); error.set(None); },
            }
        }
    }
}

#[component]
fn MergeStrategy(merge_strategy: Signal<String>) -> Element {
    let mut merge_strategy = merge_strategy;

    rsx! {
        div { class: "form-group mb-md",
            label { class: "form-label", "Merge Strategy" }
            select {
                class: "form-select", value: "{merge_strategy}",
                onchange: move |e| { merge_strategy.set(e.value()); },
                option { value: "merge", "Merge (add new, update existing)" }
                option { value: "replace", "Replace all existing rules" }
                option { value: "add_only", "Add only new rules" }
                option { value: "update_only", "Update existing rules only" }
            }
            p { class: "form-help-text", style: HELP_STYLE,
                {merge_strategy_help(merge_strategy.read().as_str())}
            }
        }
    }
}

fn merge_strategy_help(value: &str) -> &'static str {
    match value {
        "replace" => "All existing rules will be replaced with imported rules.",
        "add_only" => "Only rules with new IDs will be added. Existing rules unchanged.",
        "update_only" => "Only existing rules will be updated. New rules ignored.",
        _ => "New rules will be added, existing rules with same ID will be updated.",
    }
}

#[component]
fn Stats(rule_count: usize) -> Element {
    rsx! {
        div { style: STATS_STYLE,
            p { style: STATS_TEXT_STYLE, "Current rules: {rule_count}" }
        }
    }
}

#[component]
fn Actions(
    is_empty: bool,
    is_busy: bool,
    on_close: EventHandler<()>,
    on_load: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        div { class: "flex justify-end gap-sm mt-lg",
            Button { variant: ButtonVariant::Secondary, onclick: move |_| { on_close.call(()); }, "Cancel" }
            Button {
                variant: ButtonVariant::Primary,
                is_disabled: is_empty || is_busy,
                onclick: on_load,
                if is_busy { "Importing..." } else { "Import Rules" }
            }
        }
    }
}
