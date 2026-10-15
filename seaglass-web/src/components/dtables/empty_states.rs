//! Empty state components for the data tables view

use dioxus::prelude::*;


/// Component shown when no data is available
#[component]
pub fn NoDataAvailable() -> Element {

    rsx! {
        div {
            class: "empty-state",
            "data-testid": "empty-state-no-data",
            div {
                class: "empty-state-content",
                h3 { "No data available" }
                p { "Choose an input file and run the pipeline to inspect its output." }
                p { "Use File → Import Pipeline to open an existing pipeline." }
            }
        }
    }
}

/// Component shown when no node is selected
#[component]
pub fn NoNodeSelected() -> Element {

    rsx! {
        div {
            class: "empty-state",
            "data-testid": "empty-state-no-node",
            div {
                class: "empty-state-content empty-state-info",
                h3 { "No node selected" }
                p { "Select a node to inspect its input, output, and validation results." }
                p { "Add a node from the flow controls or import an existing pipeline." }
            }
        }
    }
}

/// Component shown when selected node is not found
#[component]
pub fn NodeNotFound(node_id: String) -> Element {
    rsx! {
        div {
            class: "alert alert-error",
            "data-testid": "empty-state-node-not-found",
            p { "Node not found: {node_id}" }
        }
    }
}
