//! Test-only state reset hook for browser E2E session reuse.
//!
//! Functional core: build deterministic fixture state and summarize it without
//! browser access. Imperative shell: install a debug-only `window.__SEAGLASS_TEST__.resetState()`
//! hook that resets in-memory app radios and visible panels.

use crate::commands::CommandHistory;
use crate::models::DataChannel;
use dioxus::prelude::{Signal, WritableExt};
use dioxus_radio::prelude::Radio;
use seaglass_types::pipeline::Pipeline;
use serde::{Deserialize, Serialize};

#[cfg(all(target_arch = "wasm32", debug_assertions))]
const E2E_TEST_NAMESPACE: &str = "__SEAGLASS_TEST__";
#[cfg(all(target_arch = "wasm32", debug_assertions))]
const RESET_STATE_FUNCTION: &str = "resetState";
#[cfg(all(target_arch = "wasm32", debug_assertions))]
const RESET_OK_KEY: &str = "ok";
#[cfg(all(target_arch = "wasm32", debug_assertions))]
const RESET_NODE_COUNT_KEY: &str = "nodeCount";
#[cfg(all(target_arch = "wasm32", debug_assertions))]
const RESET_TRANSFORMATION_COUNT_KEY: &str = "transformationCount";
#[cfg(all(target_arch = "wasm32", debug_assertions))]
const RESET_CAN_UNDO_KEY: &str = "canUndo";
#[cfg(all(target_arch = "wasm32", debug_assertions))]
const RESET_CAN_REDO_KEY: &str = "canRedo";
#[cfg(all(target_arch = "wasm32", debug_assertions))]
const RESET_ERROR_KEY: &str = "error";
#[cfg(all(target_arch = "wasm32", debug_assertions))]
const RESET_HOOK_INSTALL_ERROR: &str = "reset_hook_unavailable";

#[derive(Clone, Copy)]
#[cfg_attr(
    not(all(target_arch = "wasm32", debug_assertions)),
    allow(
        dead_code,
        reason = "browser E2E reset handles are assembled only by the wasm debug shell"
    )
)]
pub struct E2eStateResetHandles {
    pub global_radio: Radio<Pipeline, DataChannel>,
    pub command_history_radio: Radio<CommandHistory, DataChannel>,
    pub show_history_panel: Signal<bool>,
    pub show_advanced_validation_panel: Signal<bool>,
    pub show_error_panel: Signal<bool>,
    pub show_command_palette: Signal<bool>,
    pub show_layout_customization: Signal<bool>,
    pub show_agent_panel: Signal<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct E2eResetSnapshot {
    pub ok: bool,
    pub node_count: usize,
    pub transformation_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
}

pub fn fixture_pipeline_for_e2e_reset() -> Pipeline {
    seaglass_runtime::export::with_sample_data()
}

pub fn summarize_reset_state(pipeline: &Pipeline, history: &CommandHistory) -> E2eResetSnapshot {
    let history_state = history.state();
    E2eResetSnapshot {
        ok: true,
        node_count: pipeline.pipeline.len(),
        transformation_count: transformation_count(pipeline),
        can_undo: history_state.can_undo,
        can_redo: history_state.can_redo,
    }
}

fn transformation_count(pipeline: &Pipeline) -> usize {
    pipeline
        .pipeline
        .iter()
        .map(|node| node.transformations.len())
        .sum()
}

#[cfg_attr(
    not(all(target_arch = "wasm32", debug_assertions)),
    allow(
        dead_code,
        reason = "browser E2E reset hook is installed only by the wasm debug shell"
    )
)]
pub fn reset_e2e_state(mut handles: E2eStateResetHandles) -> E2eResetSnapshot {
    crate::services::document_persistence::clear_pipeline_document_persistence();
    crate::services::app_idle_service::clear_app_idle_operations();

    let reset_pipeline = fixture_pipeline_for_e2e_reset();
    let reset_history = CommandHistory::new();
    let snapshot = summarize_reset_state(&reset_pipeline, &reset_history);

    **handles.global_radio.write() = reset_pipeline;
    **handles.command_history_radio.write() = reset_history;
    reset_e2e_panels(handles);

    snapshot
}

#[cfg_attr(
    not(all(target_arch = "wasm32", debug_assertions)),
    allow(
        dead_code,
        reason = "browser E2E reset hook is installed only by the wasm debug shell"
    )
)]
fn reset_e2e_panels(mut handles: E2eStateResetHandles) {
    handles.show_history_panel.set(false);
    handles.show_advanced_validation_panel.set(false);
    handles.show_error_panel.set(false);
    handles.show_command_palette.set(false);
    handles.show_layout_customization.set(false);
    handles.show_agent_panel.set(true);
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
pub fn install_e2e_state_reset_hook(handles: E2eStateResetHandles) {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };
    let namespace = test_namespace(&window);
    let reset_state = Closure::<dyn Fn() -> wasm_bindgen::JsValue>::new(move || {
        reset_snapshot_js_value(&reset_e2e_state(handles))
    });

    let _ = js_sys::Reflect::set(
        &namespace,
        &wasm_bindgen::JsValue::from_str(RESET_STATE_FUNCTION),
        reset_state.as_ref().unchecked_ref(),
    );
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &wasm_bindgen::JsValue::from_str(E2E_TEST_NAMESPACE),
        &namespace,
    );
    reset_state.forget();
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
fn reset_snapshot_js_value(snapshot: &E2eResetSnapshot) -> wasm_bindgen::JsValue {
    let object = js_sys::Object::new();
    set_js_bool(&object, RESET_OK_KEY, snapshot.ok);
    set_js_usize(&object, RESET_NODE_COUNT_KEY, snapshot.node_count);
    set_js_usize(
        &object,
        RESET_TRANSFORMATION_COUNT_KEY,
        snapshot.transformation_count,
    );
    set_js_bool(&object, RESET_CAN_UNDO_KEY, snapshot.can_undo);
    set_js_bool(&object, RESET_CAN_REDO_KEY, snapshot.can_redo);
    object.into()
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn reset_error_js_value(message: &str) -> wasm_bindgen::JsValue {
    let object = js_sys::Object::new();
    set_js_bool(&object, RESET_OK_KEY, false);
    set_js_string(&object, RESET_ERROR_KEY, message);
    object.into()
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
fn set_js_usize(object: &js_sys::Object, key: &str, value: usize) {
    let _ = js_sys::Reflect::set(
        object,
        &wasm_bindgen::JsValue::from_str(key),
        &wasm_bindgen::JsValue::from_f64(value as f64),
    );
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
#[allow(dead_code)]
pub fn reset_hook_unavailable_value() -> wasm_bindgen::JsValue {
    reset_error_js_value(RESET_HOOK_INSTALL_ERROR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_pipeline_for_e2e_reset_has_visible_sample_data() {
        let pipeline = fixture_pipeline_for_e2e_reset();
        let history = CommandHistory::new();
        let snapshot = summarize_reset_state(&pipeline, &history);

        assert!(snapshot.ok);
        assert!(snapshot.node_count > 0);
        assert!(!snapshot.can_undo);
        assert!(!snapshot.can_redo);
    }

    #[test]
    fn summarize_reset_state_handles_empty_pipeline_without_panic() {
        let pipeline = Pipeline::default();
        let history = CommandHistory::new();
        let snapshot = summarize_reset_state(&pipeline, &history);

        assert!(snapshot.ok);
        assert_eq!(snapshot.node_count, 0);
        assert_eq!(snapshot.transformation_count, 0);
        assert!(!snapshot.can_undo);
        assert!(!snapshot.can_redo);
    }
}
