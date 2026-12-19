//! Read-only app-state snapshots for browser E2E diagnostics.
//!
//! Functional core: summarize explicit pipeline, panel, and idle facts into a
//! versioned snapshot. Imperative shell: install a debug-only
//! `window.__SEAGLASS_TEST__.appState()` hook that reads current Dioxus state
//! without mutating browser, storage, radio, DOM, timestamp, or ID state.

use crate::models::DataChannel;
use dioxus::prelude::Signal;
use dioxus_radio::prelude::Radio;
use seaglass_kernel::pipeline::input::InputSource;
use seaglass_types::pipeline::{Node, Pipeline};
use serde::{Deserialize, Serialize};

pub const APP_STATE_SCHEMA_VERSION: u32 = 1;

#[cfg(all(target_arch = "wasm32", debug_assertions))]
const E2E_TEST_NAMESPACE: &str = "__SEAGLASS_TEST__";
#[cfg(all(target_arch = "wasm32", debug_assertions))]
const APP_STATE_FUNCTION: &str = "appState";

#[derive(Clone, Copy)]
#[cfg_attr(
    not(all(target_arch = "wasm32", debug_assertions)),
    allow(
        dead_code,
        reason = "browser E2E app-state handles are assembled only by the wasm debug shell"
    )
)]
pub struct E2eAppStateSnapshotHandles {
    pub global_radio: Radio<Pipeline, DataChannel>,
    pub show_command_palette: Signal<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eAppStateSnapshot {
    pub schema_version: u32,
    pub node_count: usize,
    pub transformation_count: usize,
    pub selected_node_id: Option<String>,
    pub command_palette_open: bool,
    pub flow: E2eFlowSnapshot,
    pub table: E2eTableSnapshot,
    pub pending: E2ePendingSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eFlowSnapshot {
    pub available: bool,
    pub edge_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eTableSnapshot {
    pub available: bool,
    pub ready: bool,
    pub node_id: Option<String>,
    pub row_count: Option<usize>,
    pub column_count: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2ePendingSnapshot {
    pub total: usize,
    pub labels: Vec<String>,
}

pub fn summarize_app_state(
    pipeline: &Pipeline,
    command_palette_open: bool,
    idle: crate::services::app_idle_service::AppIdleState,
) -> E2eAppStateSnapshot {
    E2eAppStateSnapshot {
        schema_version: APP_STATE_SCHEMA_VERSION,
        node_count: pipeline.pipeline.len(),
        transformation_count: transformation_count(pipeline),
        selected_node_id: pipeline.selected_node_id.clone(),
        command_palette_open,
        flow: flow_snapshot(pipeline),
        table: table_snapshot(pipeline),
        pending: pending_snapshot(idle),
    }
}

fn transformation_count(pipeline: &Pipeline) -> usize {
    pipeline
        .pipeline
        .iter()
        .map(|node| node.transformations.len())
        .sum()
}

fn flow_snapshot(pipeline: &Pipeline) -> E2eFlowSnapshot {
    E2eFlowSnapshot {
        available: true,
        edge_count: flow_edge_count(&pipeline.pipeline),
    }
}

fn flow_edge_count(nodes: &[Node]) -> usize {
    nodes
        .iter()
        .map(|node| edge_count_for_node(node, nodes))
        .sum()
}

fn edge_count_for_node(node: &Node, nodes: &[Node]) -> usize {
    input_source_edge_count(&node.input_source, nodes)
        + node
            .join_source
            .as_ref()
            .map(|source| input_source_edge_count(source, nodes))
            .unwrap_or_default()
}

fn input_source_edge_count(source: &InputSource, nodes: &[Node]) -> usize {
    match source.get_node_id() {
        Some(source_id) if nodes.iter().any(|node| node.id == source_id) => 1,
        _ => 0,
    }
}

fn table_snapshot(pipeline: &Pipeline) -> E2eTableSnapshot {
    if let Some(selected_node) = selected_node(pipeline) {
        return node_table_snapshot(selected_node);
    }

    if let Some(output_node) = last_output_node(pipeline) {
        return node_table_snapshot(output_node);
    }

    if pipeline.file_loaded {
        return dataframe_table_snapshot(None, &pipeline.original_df);
    }

    unavailable_table_snapshot()
}

fn selected_node(pipeline: &Pipeline) -> Option<&Node> {
    let selected_id = pipeline.selected_node_id.as_deref()?;
    pipeline.pipeline.iter().find(|node| node.id == selected_id)
}

fn last_output_node(pipeline: &Pipeline) -> Option<&Node> {
    pipeline
        .pipeline
        .iter()
        .rev()
        .find(|node| node.output_df.is_some())
}

fn node_table_snapshot(node: &Node) -> E2eTableSnapshot {
    match node.output_df.as_ref() {
        Some(output_df) => dataframe_table_snapshot(Some(node.id.to_string()), output_df),
        None => E2eTableSnapshot {
            available: true,
            ready: false,
            node_id: Some(node.id.to_string()),
            row_count: None,
            column_count: None,
        },
    }
}

fn dataframe_table_snapshot(
    node_id: Option<String>,
    dataframe: &seaglass_dataframe_model::shared_df::SharedDataFrame,
) -> E2eTableSnapshot {
    E2eTableSnapshot {
        available: true,
        ready: true,
        node_id,
        row_count: Some(dataframe.height()),
        column_count: Some(dataframe.width()),
    }
}

fn unavailable_table_snapshot() -> E2eTableSnapshot {
    E2eTableSnapshot {
        available: false,
        ready: false,
        node_id: None,
        row_count: None,
        column_count: None,
    }
}

fn pending_snapshot(idle: crate::services::app_idle_service::AppIdleState) -> E2ePendingSnapshot {
    E2ePendingSnapshot {
        total: idle.pending_total,
        labels: idle.pending_labels,
    }
}

#[cfg_attr(
    not(all(target_arch = "wasm32", debug_assertions)),
    allow(
        dead_code,
        reason = "browser E2E app-state hook is installed only by the wasm debug shell"
    )
)]
pub fn current_app_state_snapshot(handles: E2eAppStateSnapshotHandles) -> E2eAppStateSnapshot {
    let pipeline = handles.global_radio.read();
    summarize_app_state(
        &pipeline,
        (handles.show_command_palette)(),
        crate::services::app_idle_service::current_app_idle_state(),
    )
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
pub fn install_app_state_snapshot_hook(handles: E2eAppStateSnapshotHandles) {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };
    let namespace = test_namespace(&window);
    let app_state = Closure::<dyn Fn() -> wasm_bindgen::JsValue>::new(move || {
        app_state_snapshot_js_value(&current_app_state_snapshot(handles))
    });

    let _ = js_sys::Reflect::set(
        &namespace,
        &wasm_bindgen::JsValue::from_str(APP_STATE_FUNCTION),
        app_state.as_ref().unchecked_ref(),
    );
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &wasm_bindgen::JsValue::from_str(E2E_TEST_NAMESPACE),
        &namespace,
    );
    app_state.forget();
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn test_namespace(window: &web_sys::Window) -> js_sys::Object {
    let namespace_key = wasm_bindgen::JsValue::from_str(E2E_TEST_NAMESPACE);
    match js_sys::Reflect::get(window.as_ref(), &namespace_key) {
        Ok(value) if value.is_object() => value.into(),
        _ => js_sys::Object::new(),
    }
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn app_state_snapshot_js_value(snapshot: &E2eAppStateSnapshot) -> wasm_bindgen::JsValue {
    let object = js_sys::Object::new();
    set_js_u32(&object, "schemaVersion", snapshot.schema_version);
    set_js_usize(&object, "nodeCount", snapshot.node_count);
    set_js_usize(
        &object,
        "transformationCount",
        snapshot.transformation_count,
    );
    set_js_optional_string(
        &object,
        "selectedNodeId",
        snapshot.selected_node_id.as_deref(),
    );
    set_js_bool(&object, "commandPaletteOpen", snapshot.command_palette_open);
    set_js_object(&object, "flow", &flow_js_object(&snapshot.flow));
    set_js_object(&object, "table", &table_js_object(&snapshot.table));
    set_js_object(&object, "pending", &pending_js_object(&snapshot.pending));
    object.into()
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn flow_js_object(snapshot: &E2eFlowSnapshot) -> js_sys::Object {
    let object = js_sys::Object::new();
    set_js_bool(&object, "available", snapshot.available);
    set_js_usize(&object, "edgeCount", snapshot.edge_count);
    object
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn table_js_object(snapshot: &E2eTableSnapshot) -> js_sys::Object {
    let object = js_sys::Object::new();
    set_js_bool(&object, "available", snapshot.available);
    set_js_bool(&object, "ready", snapshot.ready);
    set_js_optional_string(&object, "nodeId", snapshot.node_id.as_deref());
    set_js_optional_usize(&object, "rowCount", snapshot.row_count);
    set_js_optional_usize(&object, "columnCount", snapshot.column_count);
    object
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn pending_js_object(snapshot: &E2ePendingSnapshot) -> js_sys::Object {
    let object = js_sys::Object::new();
    set_js_usize(&object, "total", snapshot.total);
    set_js_string_array(&object, "labels", &snapshot.labels);
    object
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn set_js_bool(object: &js_sys::Object, key: &str, value: bool) {
    let _ = js_sys::Reflect::set(
        object,
        &wasm_bindgen::JsValue::from_str(key),
        &wasm_bindgen::JsValue::from_bool(value),
    );
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn set_js_u32(object: &js_sys::Object, key: &str, value: u32) {
    let _ = js_sys::Reflect::set(
        object,
        &wasm_bindgen::JsValue::from_str(key),
        &wasm_bindgen::JsValue::from_f64(f64::from(value)),
    );
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn set_js_usize(object: &js_sys::Object, key: &str, value: usize) {
    let _ = js_sys::Reflect::set(
        object,
        &wasm_bindgen::JsValue::from_str(key),
        &wasm_bindgen::JsValue::from_f64(value as f64),
    );
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn set_js_optional_usize(object: &js_sys::Object, key: &str, value: Option<usize>) {
    match value {
        Some(inner) => set_js_usize(object, key, inner),
        None => set_js_null(object, key),
    }
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn set_js_optional_string(object: &js_sys::Object, key: &str, value: Option<&str>) {
    match value {
        Some(inner) => set_js_string(object, key, inner),
        None => set_js_null(object, key),
    }
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn set_js_string(object: &js_sys::Object, key: &str, value: &str) {
    let _ = js_sys::Reflect::set(
        object,
        &wasm_bindgen::JsValue::from_str(key),
        &wasm_bindgen::JsValue::from_str(value),
    );
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn set_js_string_array(object: &js_sys::Object, key: &str, values: &[String]) {
    let array = js_sys::Array::new();
    for value in values {
        array.push(&wasm_bindgen::JsValue::from_str(value));
    }
    let _ = js_sys::Reflect::set(object, &wasm_bindgen::JsValue::from_str(key), &array);
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn set_js_object(object: &js_sys::Object, key: &str, value: &js_sys::Object) {
    let _ = js_sys::Reflect::set(object, &wasm_bindgen::JsValue::from_str(key), value);
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn set_js_null(object: &js_sys::Object, key: &str) {
    let _ = js_sys::Reflect::set(
        object,
        &wasm_bindgen::JsValue::from_str(key),
        &wasm_bindgen::JsValue::NULL,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_types::pipeline::Transformation;

    const NODE_A_ID: &str = "node_a";
    const NODE_B_ID: &str = "node_b";
    const MISSING_NODE_ID: &str = "node_missing";
    const TEST_TRANSFORM_TYPE: &str = "filter";
    const TEST_COLUMN: &str = "status";
    const TEST_DESCRIPTION: &str = "keep active rows";
    const EXPECTED_TWO_NODE_COUNT: usize = 2;

    fn idle_state_with_labels(
        labels: Vec<String>,
    ) -> crate::services::app_idle_service::AppIdleState {
        crate::services::app_idle_service::AppIdleState {
            is_idle: labels.is_empty(),
            pending_total: labels.len(),
            pending_pipeline_execution: 0,
            pending_file_import: 0,
            pending_command_application: 0,
            pending_render_settle: 0,
            pending_labels: labels,
        }
    }

    #[test]
    fn summarize_app_state_includes_required_contract_facts() {
        let mut source = Node::new((NODE_A_ID).try_into().expect("valid fixture ID"), "Source");
        source.add_transformation(Transformation::new(
            TEST_TRANSFORM_TYPE,
            TEST_COLUMN,
            TEST_DESCRIPTION,
        ));
        let mut target = Node::new((NODE_B_ID).try_into().expect("valid fixture ID"), "Target");
        target.input_source =
            InputSource::Node((NODE_A_ID.to_owned()).try_into().expect("valid fixture ID"));
        target.join_source = Some(InputSource::Node(
            (MISSING_NODE_ID.to_owned())
                .try_into()
                .expect("valid fixture ID"),
        ));
        let mut pipeline = Pipeline::with_nodes(vec![source, target]);
        pipeline.selected_node_id = Some(NODE_B_ID.to_owned());

        let snapshot = summarize_app_state(
            &pipeline,
            true,
            idle_state_with_labels(vec!["pipeline_execution".to_owned()]),
        );

        assert_eq!(snapshot.schema_version, APP_STATE_SCHEMA_VERSION);
        assert_eq!(snapshot.node_count, EXPECTED_TWO_NODE_COUNT);
        assert_eq!(snapshot.transformation_count, 1);
        assert_eq!(snapshot.selected_node_id.as_deref(), Some(NODE_B_ID));
        assert!(snapshot.command_palette_open);
        assert!(snapshot.flow.available);
        assert_eq!(snapshot.flow.edge_count, 1);
        assert!(snapshot.table.available);
        assert!(!snapshot.table.ready);
        assert_eq!(snapshot.table.node_id.as_deref(), Some(NODE_B_ID));
        assert_eq!(snapshot.pending.total, 1);
        assert_eq!(
            snapshot.pending.labels,
            vec!["pipeline_execution".to_owned()]
        );
    }

    #[test]
    fn summarize_app_state_explicitly_marks_absent_optional_facts() {
        let pipeline = Pipeline::new();
        let snapshot = summarize_app_state(&pipeline, false, idle_state_with_labels(Vec::new()));

        assert_eq!(snapshot.node_count, 0);
        assert_eq!(snapshot.transformation_count, 0);
        assert_eq!(snapshot.selected_node_id, None);
        assert!(!snapshot.command_palette_open);
        assert!(snapshot.flow.available);
        assert_eq!(snapshot.flow.edge_count, 0);
        assert!(!snapshot.table.available);
        assert!(!snapshot.table.ready);
        assert_eq!(snapshot.table.node_id, None);
        assert_eq!(snapshot.table.row_count, None);
        assert_eq!(snapshot.table.column_count, None);
        assert_eq!(snapshot.pending.total, 0);
        assert_eq!(snapshot.pending.labels.len(), 0);
    }

    #[test]
    fn flow_snapshot_rejects_missing_node_refs_as_edges() {
        let mut target = Node::new((NODE_B_ID).try_into().expect("valid fixture ID"), "Target");
        target.input_source = InputSource::Node(
            (MISSING_NODE_ID.to_owned())
                .try_into()
                .expect("valid fixture ID"),
        );
        let pipeline = Pipeline::with_nodes(vec![target]);
        let snapshot = summarize_app_state(&pipeline, false, idle_state_with_labels(Vec::new()));

        assert!(snapshot.flow.available);
        assert_eq!(snapshot.flow.edge_count, 0);
    }
}
