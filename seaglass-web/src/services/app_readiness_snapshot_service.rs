//! Read-only app-readiness snapshots for browser E2E synchronization.
//!
//! Functional core: derive named readiness milestones from explicit pipeline
//! and idle facts. Imperative shell: expose a debug-only `readinessState()` hook
//! that returns the current read-only snapshot without mutating app or storage
//! state.

use crate::models::DataChannel;
use dioxus_radio::prelude::Radio;
use seaglass_types::pipeline::Pipeline;
use serde::{Deserialize, Serialize};

pub const APP_READINESS_SCHEMA_VERSION: u32 = 1;
pub const APP_READINESS_GENERATION: u64 = 1;

#[cfg(all(target_arch = "wasm32", debug_assertions))]
const E2E_TEST_NAMESPACE: &str = "__SEAGLASS_TEST__";
#[cfg(all(target_arch = "wasm32", debug_assertions))]
const READINESS_STATE_FUNCTION: &str = "readinessState";

const TRUE_E2E_DEMO_TITLE: &str = "True E2E Demo Readiness";
#[cfg(test)]
const PIPELINE_EXECUTION_LABEL: &str = "pipeline_execution";
#[cfg(test)]
const FILE_IMPORT_LABEL: &str = "file_import";
#[cfg(test)]
const COMMAND_APPLICATION_LABEL: &str = "command_application";
#[cfg(test)]
const RENDER_SETTLE_LABEL: &str = "render_settle";
const IDLE_TRACKER_POISONED_LABEL: &str = "idle_tracker_poisoned";
const ERROR_MARKER: &str = "error";
const FAILED_MARKER: &str = "failed";

#[derive(Clone, Copy)]
#[cfg_attr(
    not(all(target_arch = "wasm32", debug_assertions)),
    allow(
        dead_code,
        reason = "browser E2E readiness handles are assembled only by the wasm debug shell"
    )
)]
pub struct E2eAppReadinessSnapshotHandles {
    pub global_radio: Radio<Pipeline, DataChannel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum E2eReadinessStatus {
    Unavailable,
    Pending,
    Ready,
    Error,
}

impl E2eReadinessStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::Pending => "pending",
            Self::Ready => "ready",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eAppReadinessSnapshot {
    pub schema_version: u32,
    pub generation: u64,
    pub wasm_boot: E2eReadinessMilestone,
    pub fixture_load: E2eReadinessMilestone,
    pub pipeline_execution: E2eReadinessMilestone,
    pub data_table_render: E2eReadinessMilestone,
    pub file_import: E2eReadinessMilestone,
    pub autosave_idle: E2eReadinessMilestone,
    pub demo_evidence: E2eReadinessMilestone,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eReadinessMilestone {
    pub state: E2eReadinessStatus,
    pub detail: String,
}

pub fn summarize_app_readiness(
    pipeline: &Pipeline,
    idle: crate::services::app_idle_service::AppIdleState,
) -> E2eAppReadinessSnapshot {
    let errors = readiness_errors(&idle.pending_labels);
    let has_app_error = !errors.is_empty();
    E2eAppReadinessSnapshot {
        schema_version: APP_READINESS_SCHEMA_VERSION,
        generation: APP_READINESS_GENERATION,
        wasm_boot: ready("wasm boot hook installed"),
        fixture_load: fixture_load_milestone(pipeline, has_app_error),
        pipeline_execution: pipeline_execution_milestone(pipeline, &idle, has_app_error),
        data_table_render: data_table_milestone(pipeline, has_app_error),
        file_import: file_import_milestone(pipeline, &idle, has_app_error),
        autosave_idle: autosave_milestone(&idle, has_app_error),
        demo_evidence: demo_evidence_milestone(pipeline, has_app_error),
        errors,
    }
}

fn fixture_load_milestone(pipeline: &Pipeline, has_app_error: bool) -> E2eReadinessMilestone {
    if has_app_error {
        return error("application error while checking fixture load");
    }
    if is_true_e2e_demo(pipeline) {
        return ready("true E2E demo fixture loaded");
    }
    if pipeline.pipeline.is_empty() && !pipeline.file_loaded {
        pending("no fixture nodes or input data loaded")
    } else {
        unavailable("loaded state does not identify the true E2E demo fixture")
    }
}

fn pipeline_execution_milestone(
    pipeline: &Pipeline,
    idle: &crate::services::app_idle_service::AppIdleState,
    has_app_error: bool,
) -> E2eReadinessMilestone {
    if has_app_error {
        return error("application error while checking pipeline execution");
    }
    if idle.pending_pipeline_execution > 0 {
        return pending("pipeline execution pending");
    }
    if has_output_table(pipeline) {
        ready("pipeline output table is available")
    } else if pipeline.pipeline.is_empty() {
        unavailable("no pipeline nodes are available to execute")
    } else {
        pending("pipeline has not produced an output table yet")
    }
}

fn data_table_milestone(pipeline: &Pipeline, has_app_error: bool) -> E2eReadinessMilestone {
    if has_app_error {
        return error("application error while checking data table render");
    }
    if has_output_table(pipeline) || pipeline.file_loaded {
        ready("data table has renderable data")
    } else {
        pending("data table has no renderable data yet")
    }
}

fn file_import_milestone(
    pipeline: &Pipeline,
    idle: &crate::services::app_idle_service::AppIdleState,
    has_app_error: bool,
) -> E2eReadinessMilestone {
    if has_app_error {
        return error("application error while checking file import");
    }
    if idle.pending_file_import > 0 {
        return pending("file import pending");
    }
    if pipeline.file_loaded || is_true_e2e_demo(pipeline) {
        ready("input fixture is available")
    } else {
        pending("input fixture has not loaded yet")
    }
}

fn autosave_milestone(
    idle: &crate::services::app_idle_service::AppIdleState,
    has_app_error: bool,
) -> E2eReadinessMilestone {
    if has_app_error {
        return error("application error while checking autosave idle");
    }
    if idle.pending_command_application > 0 || idle.pending_render_settle > 0 {
        return pending("command application or render settle pending");
    }
    if idle.is_idle {
        ready("app idle and safe for persistence assertions")
    } else {
        pending("other app work is pending")
    }
}

fn demo_evidence_milestone(pipeline: &Pipeline, has_app_error: bool) -> E2eReadinessMilestone {
    if has_app_error {
        return error("application error while checking demo evidence");
    }
    if is_true_e2e_demo(pipeline) && has_output_table(pipeline) && has_validation_evidence(pipeline)
    {
        return ready("demo output and validation evidence are available");
    }
    if is_true_e2e_demo(pipeline) {
        pending("demo fixture loaded; output or validation evidence not ready")
    } else {
        unavailable("current pipeline is not the true E2E demo")
    }
}

fn is_true_e2e_demo(pipeline: &Pipeline) -> bool {
    pipeline.metadata.description.contains(TRUE_E2E_DEMO_TITLE)
}

fn has_output_table(pipeline: &Pipeline) -> bool {
    pipeline
        .pipeline
        .iter()
        .any(|node| node.output_df.is_some())
        || pipeline.file_loaded
}

fn has_validation_evidence(pipeline: &Pipeline) -> bool {
    pipeline
        .pipeline
        .iter()
        .any(|node| node.validation_report.is_some())
}

fn readiness_errors(labels: &[String]) -> Vec<String> {
    let mut errors = labels
        .iter()
        .filter(|label| is_error_label(label))
        .cloned()
        .collect::<Vec<_>>();
    errors.sort();
    errors
}

fn is_error_label(label: &str) -> bool {
    let lowered = label.to_ascii_lowercase();
    label == IDLE_TRACKER_POISONED_LABEL
        || lowered.contains(ERROR_MARKER)
        || lowered.contains(FAILED_MARKER)
}

fn ready(detail: &str) -> E2eReadinessMilestone {
    milestone(E2eReadinessStatus::Ready, detail)
}

fn pending(detail: &str) -> E2eReadinessMilestone {
    milestone(E2eReadinessStatus::Pending, detail)
}

fn unavailable(detail: &str) -> E2eReadinessMilestone {
    milestone(E2eReadinessStatus::Unavailable, detail)
}

fn error(detail: &str) -> E2eReadinessMilestone {
    milestone(E2eReadinessStatus::Error, detail)
}

fn milestone(state: E2eReadinessStatus, detail: &str) -> E2eReadinessMilestone {
    E2eReadinessMilestone {
        state,
        detail: detail.to_owned(),
    }
}

#[cfg_attr(
    not(all(target_arch = "wasm32", debug_assertions)),
    allow(
        dead_code,
        reason = "browser E2E readiness hook is installed only by the wasm debug shell"
    )
)]
pub fn current_app_readiness_snapshot(
    handles: E2eAppReadinessSnapshotHandles,
) -> E2eAppReadinessSnapshot {
    let pipeline = handles.global_radio.read();
    summarize_app_readiness(
        &pipeline,
        crate::services::app_idle_service::current_app_idle_state(),
    )
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
pub fn install_app_readiness_snapshot_hook(handles: E2eAppReadinessSnapshotHandles) {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };
    let namespace = test_namespace(&window);
    let readiness_state = Closure::<dyn Fn() -> wasm_bindgen::JsValue>::new(move || {
        readiness_snapshot_js_value(&current_app_readiness_snapshot(handles))
    });

    let _ = js_sys::Reflect::set(
        &namespace,
        &wasm_bindgen::JsValue::from_str(READINESS_STATE_FUNCTION),
        readiness_state.as_ref().unchecked_ref(),
    );
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &wasm_bindgen::JsValue::from_str(E2E_TEST_NAMESPACE),
        &namespace,
    );
    readiness_state.forget();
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
fn readiness_snapshot_js_value(snapshot: &E2eAppReadinessSnapshot) -> wasm_bindgen::JsValue {
    let object = js_sys::Object::new();
    set_js_u32(&object, "schemaVersion", snapshot.schema_version);
    set_js_u64(&object, "generation", snapshot.generation);
    set_js_milestone(&object, "wasmBoot", &snapshot.wasm_boot);
    set_js_milestone(&object, "fixtureLoad", &snapshot.fixture_load);
    set_js_milestone(&object, "pipelineExecution", &snapshot.pipeline_execution);
    set_js_milestone(&object, "dataTableRender", &snapshot.data_table_render);
    set_js_milestone(&object, "fileImport", &snapshot.file_import);
    set_js_milestone(&object, "autosaveIdle", &snapshot.autosave_idle);
    set_js_milestone(&object, "demoEvidence", &snapshot.demo_evidence);
    set_js_string_array(&object, "errors", &snapshot.errors);
    object.into()
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn milestone_js_object(milestone: &E2eReadinessMilestone) -> js_sys::Object {
    let object = js_sys::Object::new();
    set_js_string(&object, "state", milestone.state.as_str());
    set_js_string(&object, "detail", &milestone.detail);
    object
}

#[cfg(all(target_arch = "wasm32", debug_assertions))]
fn set_js_milestone(object: &js_sys::Object, key: &str, value: &E2eReadinessMilestone) {
    let milestone = milestone_js_object(value);
    let _ = js_sys::Reflect::set(object, &wasm_bindgen::JsValue::from_str(key), &milestone);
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
fn set_js_u64(object: &js_sys::Object, key: &str, value: u64) {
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
    use seaglass_types::pipeline::{Node, Transformation};

    const DEMO_NODE_ID: &str = "demo_node";
    const VALIDATION_TYPE: &str = "validate";
    const VALIDATION_COLUMN: &str = "status";
    const VALIDATION_DESCRIPTION: &str = "check status";

    fn idle(labels: Vec<String>) -> crate::services::app_idle_service::AppIdleState {
        crate::services::app_idle_service::AppIdleState {
            is_idle: labels.is_empty(),
            pending_total: labels.len(),
            pending_pipeline_execution: labels
                .iter()
                .filter(|label| label.as_str() == PIPELINE_EXECUTION_LABEL)
                .count(),
            pending_file_import: labels
                .iter()
                .filter(|label| label.as_str() == FILE_IMPORT_LABEL)
                .count(),
            pending_command_application: labels
                .iter()
                .filter(|label| label.as_str() == COMMAND_APPLICATION_LABEL)
                .count(),
            pending_render_settle: labels
                .iter()
                .filter(|label| label.as_str() == RENDER_SETTLE_LABEL)
                .count(),
            pending_labels: labels,
        }
    }

    fn demo_pipeline_with_output_and_validation() -> Pipeline {
        let mut node = Node::new(
            (DEMO_NODE_ID).try_into().expect("valid fixture ID"),
            "Validate customers",
        );
        node.add_transformation(Transformation::new(
            VALIDATION_TYPE,
            VALIDATION_COLUMN,
            VALIDATION_DESCRIPTION,
        ));
        node.validation_report = Some(seaglass_types::pipeline::ValidationReport::new());
        let mut pipeline = Pipeline::with_nodes(vec![node]);
        pipeline.metadata.description = TRUE_E2E_DEMO_TITLE.to_owned();
        pipeline.file_loaded = true;
        pipeline
    }

    #[test]
    fn summarize_app_readiness_reports_ready_demo_milestones() {
        let pipeline = demo_pipeline_with_output_and_validation();
        let snapshot = summarize_app_readiness(&pipeline, idle(Vec::new()));

        assert_eq!(snapshot.schema_version, APP_READINESS_SCHEMA_VERSION);
        assert_eq!(snapshot.generation, APP_READINESS_GENERATION);
        assert_eq!(snapshot.wasm_boot.state, E2eReadinessStatus::Ready);
        assert_eq!(snapshot.fixture_load.state, E2eReadinessStatus::Ready);
        assert_eq!(snapshot.file_import.state, E2eReadinessStatus::Ready);
        assert_eq!(snapshot.autosave_idle.state, E2eReadinessStatus::Ready);
        assert_eq!(snapshot.data_table_render.state, E2eReadinessStatus::Ready);
        assert_eq!(snapshot.pipeline_execution.state, E2eReadinessStatus::Ready);
        assert_eq!(snapshot.demo_evidence.state, E2eReadinessStatus::Ready);
        assert_eq!(snapshot.errors.len(), 0);
    }

    #[test]
    fn summarize_app_readiness_reports_pending_work() {
        let mut pipeline = Pipeline::new();
        pipeline.metadata.description = TRUE_E2E_DEMO_TITLE.to_owned();
        let snapshot = summarize_app_readiness(
            &pipeline,
            idle(vec![
                PIPELINE_EXECUTION_LABEL.to_owned(),
                FILE_IMPORT_LABEL.to_owned(),
                RENDER_SETTLE_LABEL.to_owned(),
            ]),
        );

        assert_eq!(snapshot.fixture_load.state, E2eReadinessStatus::Ready);
        assert_eq!(
            snapshot.pipeline_execution.state,
            E2eReadinessStatus::Pending
        );
        assert_eq!(snapshot.file_import.state, E2eReadinessStatus::Pending);
        assert_eq!(snapshot.autosave_idle.state, E2eReadinessStatus::Pending);
        assert_eq!(
            snapshot.data_table_render.state,
            E2eReadinessStatus::Pending
        );
        assert_eq!(snapshot.demo_evidence.state, E2eReadinessStatus::Pending);
    }

    #[test]
    fn summarize_app_readiness_reports_foreign_fixture_as_unavailable() {
        let pipeline = Pipeline::new();
        let snapshot = summarize_app_readiness(&pipeline, idle(Vec::new()));

        assert_eq!(snapshot.fixture_load.state, E2eReadinessStatus::Pending);
        assert_eq!(
            snapshot.demo_evidence.state,
            E2eReadinessStatus::Unavailable
        );
    }

    #[test]
    fn summarize_app_readiness_reports_app_error_blockers() {
        let pipeline = demo_pipeline_with_output_and_validation();
        let snapshot = summarize_app_readiness(
            &pipeline,
            idle(vec!["pipeline_execution_failed".to_owned()]),
        );

        assert_eq!(snapshot.pipeline_execution.state, E2eReadinessStatus::Error);
        assert_eq!(snapshot.data_table_render.state, E2eReadinessStatus::Error);
        assert_eq!(
            snapshot.errors,
            vec!["pipeline_execution_failed".to_owned()]
        );
    }
}
