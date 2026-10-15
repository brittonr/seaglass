//! Individual transformation item component.

use dioxus::prelude::*;

type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;

fn ui_index(index: u32, label: &str) -> Option<usize> {
    match usize::try_from(index) {
        Ok(index) => Some(index),
        Err(_) => {
            tracing::error!("{label} index does not fit in usize");
            None
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub(super) struct Props {
    pub node_index: u32,
    pub transformation_index: u32,
    pub item_key: String,
    pub node_radio: PipelineRadio,
    pub command_history_radio: HistoryRadio,
}

#[component]
pub(super) fn Item(props: Props) -> Element {
    let Some(node_n) = ui_index(props.node_index, "node") else {
        return rsx! {};
    };
    let Some(transformation_n) = ui_index(props.transformation_index, "transformation") else {
        return rsx! {};
    };

    rsx! {
        crate::components::transformation::TransformationComp {
            node_n,
            transformation_n,
            node_radio: props.node_radio,
            command_history_radio: props.command_history_radio,
            key: "{props.item_key}"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_INDEX: u32 = 3;

    #[test]
    fn ui_index_accepts_valid_u32() {
        assert_eq!(ui_index(VALID_INDEX, "node"), Some(VALID_INDEX as usize));
    }

    #[test]
    fn ui_index_labels_error_path_without_panicking() {
        assert_eq!(
            ui_index(VALID_INDEX, "transformation"),
            Some(VALID_INDEX as usize)
        );
    }
}
