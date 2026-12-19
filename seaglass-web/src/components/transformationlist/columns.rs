//! Column management tab content.

use dioxus::prelude::*;

type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;
type FrameHandle = seaglass_viewmodel::display::domain_types::FrameHandle;

#[derive(Props, Clone, PartialEq)]
pub(super) struct Props {
    pub data_frame: Option<FrameHandle>,
    pub node_id: String,
    pub node_radio: PipelineRadio,
    pub command_history_radio: HistoryRadio,
}

#[component]
pub(super) fn ColumnManagementTab(props: Props) -> Element {
    rsx! {
        div {
            class: "column-management-tab-content",
            "data-testid": "column-management-tab",
            crate::components::column::management::panel::view::View {
                data_frame: props.data_frame,
                node_id: props.node_id,
                radio: props.node_radio,
                command_history_radio: props.command_history_radio,
            }
        }
    }
}
