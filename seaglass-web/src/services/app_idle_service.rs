//! Test-only app-idle observation for browser E2E synchronization.
//!
//! Functional core: `IdleTracker` turns explicit begin/end events into a
//! bounded `AppIdleState`. The WASM installer is the shell that exposes the
//! current snapshot to browser tests.

use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

#[cfg(all(target_arch = "wasm32", debug_assertions))]
const IDLE_TEST_NAMESPACE: &str = "__SEAGLASS_TEST__";
#[cfg(all(target_arch = "wasm32", debug_assertions))]
const IDLE_STATE_FUNCTION: &str = "idleState";
const PIPELINE_EXECUTION_LABEL: &str = "pipeline_execution";
const FILE_IMPORT_LABEL: &str = "file_import";
const COMMAND_APPLICATION_LABEL: &str = "command_application";
const RENDER_SETTLE_LABEL: &str = "render_settle";

static GLOBAL_IDLE_TRACKER: OnceLock<Mutex<IdleTracker>> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppIdleState {
    pub is_idle: bool,
    pub pending_total: usize,
    pub pending_pipeline_execution: usize,
    pub pending_file_import: usize,
    pub pending_command_application: usize,
    pub pending_render_settle: usize,
    pub pending_labels: Vec<String>,
}

#[derive(Debug, Default)]
pub struct IdleTracker {
    pending_labels: Vec<String>,
}

impl IdleTracker {
    pub fn begin_operation(&mut self, label: &str) {
        debug_assert_ne!(label.trim().len(), 0);
        self.pending_labels.push(label.to_owned());
    }

    pub fn finish_operation(&mut self, label: &str) {
        debug_assert_ne!(label.trim().len(), 0);
        if let Some(index) = self.pending_labels.iter().position(|entry| entry == label) {
            self.pending_labels.remove(index);
        }
    }

    pub fn snapshot(&self) -> AppIdleState {
        build_idle_state(&self.pending_labels)
    }

    pub fn clear(&mut self) {
        self.pending_labels.clear();
    }
}

#[derive(Debug)]
pub struct AppIdleOperation {
    label: String,
}

impl Drop for AppIdleOperation {
    fn drop(&mut self) {
        finish_app_idle_operation(&self.label);
    }
}

#[allow(dead_code)]
pub fn begin_pipeline_execution() -> AppIdleOperation {
    begin_app_idle_operation(PIPELINE_EXECUTION_LABEL)
}

#[allow(dead_code)]
pub fn begin_file_import() -> AppIdleOperation {
    begin_app_idle_operation(FILE_IMPORT_LABEL)
}

#[allow(dead_code)]
pub fn begin_command_application() -> AppIdleOperation {
    begin_app_idle_operation(COMMAND_APPLICATION_LABEL)
}

#[allow(dead_code)]
pub fn begin_render_settle() -> AppIdleOperation {
    begin_app_idle_operation(RENDER_SETTLE_LABEL)
}

#[cfg_attr(
    not(all(target_arch = "wasm32", debug_assertions)),
    allow(
        dead_code,
        reason = "browser E2E idle hook is installed only by the wasm debug shell"
    )
)]
pub fn current_app_idle_state() -> AppIdleState {
    let tracker = global_idle_tracker();
    match tracker.lock() {
        Ok(guard) => guard.snapshot(),
        Err(_) => build_idle_state(&["idle_tracker_poisoned".to_owned()]),
    }
}

#[cfg_attr(
    not(all(target_arch = "wasm32", debug_assertions)),
    allow(
        dead_code,
        reason = "browser E2E reset hook is installed only by the wasm debug shell"
    )
)]
pub fn clear_app_idle_operations() {
    let tracker = global_idle_tracker();
    if let Ok(mut guard) = tracker.lock() {
        guard.clear();
    }
}

fn begin_app_idle_operation(label: &str) -> AppIdleOperation {
    let tracker = global_idle_tracker();
    if let Ok(mut guard) = tracker.lock() {
        guard.begin_operation(label);
    }

    AppIdleOperation {
        label: label.to_owned(),
    }
}

fn finish_app_idle_operation(label: &str) {
    let tracker = global_idle_tracker();
    if let Ok(mut guard) = tracker.lock() {
        guard.finish_operation(label);
    }
}

fn global_idle_tracker() -> &'static Mutex<IdleTracker> {
    GLOBAL_IDLE_TRACKER.get_or_init(|| Mutex::new(IdleTracker::default()))
}

fn build_idle_state(labels: &[String]) -> AppIdleState {
    let mut pending_labels = labels.to_vec();
    pending_labels.sort();

    AppIdleState {
        is_idle: pending_labels.is_empty(),
        pending_total: pending_labels.len(),
        pending_pipeline_execution: count_label(&pending_labels, PIPELINE_EXECUTION_LABEL),
        pending_file_import: count_label(&pending_labels, FILE_IMPORT_LABEL),
        pending_command_application: count_label(&pending_labels, COMMAND_APPLICATION_LABEL),
        pending_render_settle: count_label(&pending_labels, RENDER_SETTLE_LABEL),
        pending_labels,
    }
}

fn count_label(labels: &[String], needle: &str) -> usize {
    labels
        .iter()
        .filter(|label| label.as_str() == needle)
        .count()
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
pub fn install_app_idle_test_hook() {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };
    let namespace = test_namespace(&window);
    let idle_state = Closure::<dyn Fn() -> wasm_bindgen::JsValue>::new(move || {
        idle_state_js_value(&current_app_idle_state())
    });

    let _ = js_sys::Reflect::set(
        &namespace,
        &wasm_bindgen::JsValue::from_str(IDLE_STATE_FUNCTION),
        idle_state.as_ref().unchecked_ref(),
    );
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &wasm_bindgen::JsValue::from_str(IDLE_TEST_NAMESPACE),
        &namespace,
    );
    idle_state.forget();
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn test_namespace(window: &web_sys::Window) -> js_sys::Object {
    let namespace_key = wasm_bindgen::JsValue::from_str(IDLE_TEST_NAMESPACE);
    match js_sys::Reflect::get(window.as_ref(), &namespace_key) {
        Ok(value) if value.is_object() => value.into(),
        _ => js_sys::Object::new(),
    }
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn idle_state_js_value(state: &AppIdleState) -> wasm_bindgen::JsValue {
    let object = js_sys::Object::new();
    set_js_bool(&object, "isIdle", state.is_idle);
    set_js_usize(&object, "pendingTotal", state.pending_total);
    set_js_usize(
        &object,
        "pendingPipelineExecution",
        state.pending_pipeline_execution,
    );
    set_js_usize(&object, "pendingFileImport", state.pending_file_import);
    set_js_usize(
        &object,
        "pendingCommandApplication",
        state.pending_command_application,
    );
    set_js_usize(&object, "pendingRenderSettle", state.pending_render_settle);
    set_js_string_array(&object, "pendingLabels", &state.pending_labels);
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
    let value_f64 = value as f64;
    let _ = js_sys::Reflect::set(
        object,
        &wasm_bindgen::JsValue::from_str(key),
        &wasm_bindgen::JsValue::from_f64(value_f64),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_tracker_reports_idle_initial_state() {
        let tracker = IdleTracker::default();
        let state = tracker.snapshot();

        assert!(state.is_idle);
        assert_eq!(state.pending_total, 0);
        assert_eq!(state.pending_labels.len(), 0);
    }

    #[test]
    fn idle_tracker_reports_pending_work_by_label() {
        let mut tracker = IdleTracker::default();
        tracker.begin_operation(PIPELINE_EXECUTION_LABEL);
        tracker.begin_operation(FILE_IMPORT_LABEL);
        tracker.begin_operation(PIPELINE_EXECUTION_LABEL);

        let state = tracker.snapshot();

        assert!(!state.is_idle);
        assert_eq!(state.pending_total, 3);
        assert_eq!(state.pending_pipeline_execution, 2);
        assert_eq!(state.pending_file_import, 1);
        assert_eq!(state.pending_command_application, 0);
        assert_eq!(state.pending_render_settle, 0);
        assert_eq!(
            state.pending_labels,
            vec![
                FILE_IMPORT_LABEL.to_owned(),
                PIPELINE_EXECUTION_LABEL.to_owned(),
                PIPELINE_EXECUTION_LABEL.to_owned(),
            ]
        );
    }

    #[test]
    fn idle_tracker_finish_removes_one_matching_label() {
        let mut tracker = IdleTracker::default();
        tracker.begin_operation(COMMAND_APPLICATION_LABEL);
        tracker.begin_operation(COMMAND_APPLICATION_LABEL);
        tracker.finish_operation(COMMAND_APPLICATION_LABEL);

        let state = tracker.snapshot();

        assert!(!state.is_idle);
        assert_eq!(state.pending_total, 1);
        assert_eq!(state.pending_command_application, 1);
    }

    #[test]
    fn idle_tracker_ignores_unknown_finish_without_underflow() {
        let mut tracker = IdleTracker::default();
        tracker.finish_operation(RENDER_SETTLE_LABEL);

        let state = tracker.snapshot();

        assert!(state.is_idle);
        assert_eq!(state.pending_total, 0);
        assert_eq!(state.pending_labels.len(), 0);
    }

    #[test]
    fn idle_tracker_clear_drops_all_pending_labels() {
        let mut tracker = IdleTracker::default();
        tracker.begin_operation(PIPELINE_EXECUTION_LABEL);
        tracker.begin_operation(FILE_IMPORT_LABEL);
        tracker.clear();

        let state = tracker.snapshot();

        assert!(state.is_idle);
        assert_eq!(state.pending_total, 0);
        assert_eq!(state.pending_labels.len(), 0);
    }
}
