//! Transformations tab content.

use dioxus::prelude::*;

type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;
type Transformation = seaglass_types::pipeline::Transformation;

#[derive(Props, Clone, PartialEq)]
pub(super) struct Props {
    pub node_id: String,
    pub node_index: u32,
    pub node_name: String,
    pub transformations: Vec<Transformation>,
    pub available_transformations: Vec<String>,
    pub available_columns: Vec<String>,
    pub node_radio: PipelineRadio,
    pub command_history_radio: HistoryRadio,
}

#[component]
pub(super) fn TransformationsTab(props: Props) -> Element {
    let (sel_trans, col_sig, params_sig) = (
        use_signal(String::new),
        use_signal(String::new),
        use_signal(String::new),
    );
    let (mode_sig, custom_sig) = (
        use_signal(|| "newcolumn".to_string()),
        use_signal(String::new),
    );
    let mut add_error = use_signal(|| Option::<String>::None);
    let (mut node_radio, mut cmd_radio) = (props.node_radio, props.command_history_radio);
    let node_id = Some(props.node_id.clone());

    let on_add = move |_| {
        add_error.set(super::action::add(super::action::AddTransformationArgs {
            selected_node_id: &node_id,
            selected_transformation: &sel_trans,
            column_name_signal: col_sig,
            params_signal: params_sig,
            output_mode_signal: &mode_sig,
            custom_column_signal: custom_sig,
            node_radio: &mut node_radio,
            command_history_radio: &mut cmd_radio,
        }).err());
    };

    rsx! {
        div {
            class: "transformation-tab-content",
            "data-testid": "transformations-tab",
            super::controls::TransformationControls {
                available_transformations: props.available_transformations.clone(),
                available_columns: props.available_columns.clone(),
                selected_transformation: sel_trans,
                column_name_signal: col_sig,
                params_signal: params_sig,
                output_mode_signal: mode_sig,
                custom_column_signal: custom_sig,
                on_add,
            }
            if let Some(error) = add_error() {
                div { class: "alert alert-error", role: "alert", "{error}" }
            }
            super::list::Section {
                node_id: props.node_id.clone(),
                node_index: props.node_index,
                transformations: props.transformations.clone(),
                node_radio: props.node_radio,
                command_history_radio: props.command_history_radio,
            }
        }
    }
}
