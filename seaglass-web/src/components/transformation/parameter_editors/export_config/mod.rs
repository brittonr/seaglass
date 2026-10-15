//! Export configuration editor component.

use dioxus::prelude::*;
use dioxus_radio::prelude::Radio;

mod model;
mod shell;
mod view;

#[component]
pub fn ExportConfigEditor(
    n: usize,
    t: usize,
    transformation_params: Option<std::collections::HashMap<String, String>>,
    node_radio: Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>,
    command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) -> Element {
    let initial = match model::initial_params(&transformation_params) {
        Ok(initial) => initial,
        Err(error) => {
            tracing::warn!("Invalid export config editor facts: {error}");
            model::ExportConfigInitialFacts::default()
        }
    };

    let path = use_signal(move || initial.output_path.clone());
    let format = use_signal(move || initial.format.clone());
    let overwrite = use_signal(move || initial.is_overwrite);
    let mode = use_signal(move || initial.dropdown.clone());
    let custom = use_signal(move || initial.custom.clone());

    let save = move || {
        let output_path = path.read().clone();
        let format_value = format.read().clone();
        let is_overwrite = *overwrite.read();
        let delimiter_value = custom.read().clone();
        let save_plan = match model::save_plan(model::ExportConfigSaveRequest {
            output_path: output_path.as_str(),
            format: format_value.as_str(),
            is_overwrite,
            delimiter_value: delimiter_value.as_str(),
        }) {
            Ok(plan) => plan,
            Err(error) => {
                tracing::warn!("Invalid export config save facts: {error}");
                return;
            }
        };
        shell::save(
            node_radio,
            command_history_radio,
            shell::SaveArgs {
                node_index: n,
                transformation_index: t,
                plan: save_plan,
            },
        );
    };

    rsx! {
        div {
            class: "export-config-compact flex-col gap-sm",
            "data-testid": "export-config",

            div { class: "export-config-label form-label", "Export Configuration:" }

            view::PathInput { path, on_save: move |_| save() }
            view::FormatControls { format, overwrite, on_save: move |_| save() }

            if format.read().as_str() == "csv" {
                view::DelimiterSection {
                    mode,
                    custom,
                    on_save: move |_| save(),
                }
            }
        }
    }
}
