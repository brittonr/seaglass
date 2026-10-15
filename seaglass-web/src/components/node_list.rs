use crate::components::NodeComp;
use crate::hooks::use_pipeline_radios_with_channel;
use crate::models::DataChannel;
use dioxus::prelude::*;

#[component]
pub fn NodeList() -> Element {
    // Subscribe to multiple channels to ensure we get updates when nodes are added/removed
    // Using NodeCreated as the primary channel since that's what most components use
    let (global_radio, _) = use_pipeline_radios_with_channel(DataChannel::NodeCreated);
    let pipeline_state = global_radio.read();
    let nodes_len = pipeline_state.pipeline.len();

    rsx! {
        div {
            class: "nodes-panel-content",
            "data-testid": "node-list",

            if nodes_len > 0 {
                // Removed the extra wrapper div to simplify the structure
                for (node_index, node) in pipeline_state.pipeline.iter().enumerate() {
                    NodeComp {
                        node_n: node_index,
                        key: "{node.id}"
                    }
                }
            } else {
                div {
                    class: "no-nodes-message",
                    "No nodes available. Create a node using the Node menu."
                }
            }
        }
    }
}
