//! Guided first-use dogfood UX.
//!
//! Functional core: classifies first-use state, starter actions, failure explainers,
//! run receipts, and target selection from explicit inputs. Imperative shell:
//! Dioxus component reads radio state and dispatches existing sample/run actions.

use dioxus::prelude::*;
use seaglass_types::pipeline::Pipeline;
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        reason = "the web composition imports Seaglass UI adapters instead of crossing the boundary into Rats"
    )
)]
use seaglass_ui::components::buttons::{Button, ButtonSize, ButtonVariant};

const EMPTY_NODE_COUNT: usize = 0;
const NO_VALIDATION_ERRORS: u32 = 0;
const FIRST_NODE_INDEX: usize = 0;
const STARTER_ACTION_COUNT: usize = 2;
const DOGFOOD_SURFACE: &str = "default-local internal dogfood browser path";
const WEB_RUNTIME_SURFACE: &str = "supported web runtime path";
const FILE_IMPORT_SURFACE: &str = "supported local file import path";
const SUPPORT_BOUNDARY: &str = "Internal dogfood only; this does not claim public-production, SLA, or customer-release readiness.";
const REDACTION_NOTICE: &str = "Receipt shows status, counts, and next action only; no raw document state, localStorage payloads, credentials, or private artifact paths.";
const LOAD_SAMPLE_ACTION_ID: &str = "load-guided-sample";
const RUN_SAMPLE_ACTION_ID: &str = "run-guided-sample";
const IMPORT_PIPELINE_ACTION_ID: &str = "import-pipeline";
const LOAD_SAMPLE_BUTTON_TEST_ID: &str = "first-use-load-guided-sample";
const RUN_SAMPLE_BUTTON_TEST_ID: &str = "first-use-run-guided-sample";
const IMPORT_HINT_TEST_ID: &str = "first-use-import-hint";
const LOAD_SAMPLE_BUTTON_LABEL: &str = "Load guided sample";
const RUN_SAMPLE_BUTTON_LABEL: &str = "Run guided sample";
const IMPORT_HINT_LABEL: &str = "Use File → Import Pipeline from the app menu.";
const EMPTY_STATUS_LABEL: &str = "No guided run yet";
const LOADED_STATUS_LABEL: &str = "Guided sample loaded";
const RUNNING_STATUS_LABEL: &str = "Guided sample is running";
const COMPLETED_STATUS_LABEL: &str = "Guided sample run completed";
const VALIDATION_FINDINGS_STATUS_LABEL: &str = "Guided sample completed with validation findings";
const NO_OUTPUT_LABEL: &str = "No output available yet";
const OUTPUT_AVAILABLE_LABEL: &str = "Output available in the selected node";
const VALIDATION_CLEAN_LABEL: &str = "Validation clean";
const VALIDATION_NOT_CHECKED_LABEL: &str = "Validation not checked yet";
const LOAD_SAMPLE_NEXT_ACTION: &str = "Load the guided sample.";
const RUN_SAMPLE_NEXT_ACTION: &str = "Run the selected sample node.";
const INSPECT_OUTPUT_NEXT_ACTION: &str =
    "Inspect output, validation results, or export a redacted CSV.";
const REVIEW_VALIDATION_NEXT_ACTION: &str =
    "Open validation results and review the redacted findings.";
const IMPORT_NEXT_ACTION: &str =
    "Use File → Import Pipeline for a repo-owned or local pipeline file.";
const FLOW_CANVAS_GUIDANCE_TEST_ID: &str = "flow-canvas-guided-start";
const NO_DATA_GUIDANCE_TEST_ID: &str = "empty-state-no-data-guidance";
const NO_NODE_GUIDANCE_TEST_ID: &str = "empty-state-no-node-guidance";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstUseActionKind {
    LoadGuidedSample,
    RunGuidedSample,
    ImportPipeline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StarterAction {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: FirstUseActionKind,
    pub supported_surface: &'static str,
    pub unsupported_boundary: &'static str,
    pub next_step: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstUseShellIntent {
    LoadGuidedSample,
    RunGuidedSample,
    ImportPipelineViaMenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstUseControlKind {
    Button,
    Hint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirstUseActionControl {
    pub kind: FirstUseControlKind,
    pub test_id: &'static str,
    pub label: &'static str,
    pub intent: FirstUseShellIntent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirstUseContext {
    pub has_loaded_pipeline: bool,
    pub has_output: bool,
    pub validation_error_count: u32,
    pub is_running: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstUseSurfaceKind {
    FlowCanvas,
    DataNoData,
    NoNodeSelected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirstUseSurfaceGuidance {
    pub test_id: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub primary_action_label: &'static str,
    pub primary_action_test_id: &'static str,
    pub next_action: &'static str,
    pub support_boundary: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstUseViewModel {
    pub title: &'static str,
    pub summary: &'static str,
    pub support_boundary: &'static str,
    pub actions: Vec<StarterAction>,
    pub receipt: RunReceiptView,
    pub failure_explainers: Vec<FailureExplanation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunReceiptView {
    pub status_label: &'static str,
    pub output_label: &'static str,
    pub validation_label: &'static str,
    pub next_action: &'static str,
    pub redaction_notice: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstUseFailureKind {
    Unsupported,
    MalformedInput,
    MissingData,
    Import,
    Execution,
    Validation,
    Export,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailureExplanation {
    pub surface: &'static str,
    pub category: &'static str,
    pub message: &'static str,
    pub next_action: &'static str,
    pub support_boundary: &'static str,
}

pub fn first_use_context_from_pipeline(pipeline: &Pipeline) -> FirstUseContext {
    if !pipeline.pipeline.is_empty() {
        debug_assert!(pipeline.pipeline.get(FIRST_NODE_INDEX).is_some());
    }

    FirstUseContext {
        has_loaded_pipeline: has_loaded_pipeline(pipeline),
        has_output: pipeline
            .pipeline
            .iter()
            .any(|node| node.output_df.is_some()),
        validation_error_count: validation_error_count(pipeline),
        is_running: pipeline.pipeline.iter().any(|node| {
            matches!(
                node.execution_state,
                seaglass_types::pipeline::NodeExecutionState::Running
            )
        }),
    }
}

pub fn build_first_use_view_model(context: &FirstUseContext) -> FirstUseViewModel {
    let actions = eligible_starter_actions(context);
    let failure_explainers = common_failure_explainers();
    debug_assert_eq!(actions.len(), STARTER_ACTION_COUNT);
    debug_assert!(!failure_explainers.is_empty());

    FirstUseViewModel {
        title: "Start with a guided dogfood sample",
        summary: "Load repo-owned sample employee data, run the supported web runtime path, and inspect the redacted result summary.",
        support_boundary: SUPPORT_BOUNDARY,
        actions,
        receipt: receipt_for_context(context),
        failure_explainers,
    }
}

pub fn eligible_starter_actions(context: &FirstUseContext) -> Vec<StarterAction> {
    if context.has_loaded_pipeline {
        vec![run_guided_sample_action(), import_pipeline_action()]
    } else {
        vec![load_guided_sample_action(), import_pipeline_action()]
    }
}

pub fn action_control_for(action: &StarterAction) -> FirstUseActionControl {
    match action.kind {
        FirstUseActionKind::LoadGuidedSample => FirstUseActionControl {
            kind: FirstUseControlKind::Button,
            test_id: LOAD_SAMPLE_BUTTON_TEST_ID,
            label: LOAD_SAMPLE_BUTTON_LABEL,
            intent: FirstUseShellIntent::LoadGuidedSample,
        },
        FirstUseActionKind::RunGuidedSample => FirstUseActionControl {
            kind: FirstUseControlKind::Button,
            test_id: RUN_SAMPLE_BUTTON_TEST_ID,
            label: RUN_SAMPLE_BUTTON_LABEL,
            intent: FirstUseShellIntent::RunGuidedSample,
        },
        FirstUseActionKind::ImportPipeline => FirstUseActionControl {
            kind: FirstUseControlKind::Hint,
            test_id: IMPORT_HINT_TEST_ID,
            label: IMPORT_HINT_LABEL,
            intent: FirstUseShellIntent::ImportPipelineViaMenu,
        },
    }
}

pub fn first_use_surface_guidance(
    surface: FirstUseSurfaceKind,
    context: &FirstUseContext,
) -> FirstUseSurfaceGuidance {
    let view_model = build_first_use_view_model(context);
    let primary_control = view_model
        .actions
        .first()
        .map(action_control_for)
        .unwrap_or(FirstUseActionControl {
            kind: FirstUseControlKind::Hint,
            test_id: IMPORT_HINT_TEST_ID,
            label: IMPORT_HINT_LABEL,
            intent: FirstUseShellIntent::ImportPipelineViaMenu,
        });
    let (test_id, title, summary) = first_use_surface_copy(surface);

    FirstUseSurfaceGuidance {
        test_id,
        title,
        summary,
        primary_action_label: primary_control.label,
        primary_action_test_id: primary_control.test_id,
        next_action: view_model.receipt.next_action,
        support_boundary: view_model.support_boundary,
    }
}

fn first_use_surface_copy(
    surface: FirstUseSurfaceKind,
) -> (&'static str, &'static str, &'static str) {
    match surface {
        FirstUseSurfaceKind::FlowCanvas => (
            FLOW_CANVAS_GUIDANCE_TEST_ID,
            "Start your first pipeline",
            "Load the guided dogfood sample, import a local pipeline, or add a node from the canvas controls.",
        ),
        FirstUseSurfaceKind::DataNoData => (
            NO_DATA_GUIDANCE_TEST_ID,
            "No data available yet",
            "Use the shared guided start path before claiming output, validation, or export evidence.",
        ),
        FirstUseSurfaceKind::NoNodeSelected => (
            NO_NODE_GUIDANCE_TEST_ID,
            "Select a node or start with a sample",
            "Choose an existing node, load the guided sample, or import a supported local pipeline.",
        ),
    }
}

pub fn receipt_for_context(context: &FirstUseContext) -> RunReceiptView {
    if context.is_running {
        return RunReceiptView {
            status_label: RUNNING_STATUS_LABEL,
            output_label: NO_OUTPUT_LABEL,
            validation_label: VALIDATION_NOT_CHECKED_LABEL,
            next_action: INSPECT_OUTPUT_NEXT_ACTION,
            redaction_notice: REDACTION_NOTICE,
        };
    }
    if context.has_output && context.validation_error_count > NO_VALIDATION_ERRORS {
        return RunReceiptView {
            status_label: VALIDATION_FINDINGS_STATUS_LABEL,
            output_label: OUTPUT_AVAILABLE_LABEL,
            validation_label: "Validation findings present",
            next_action: REVIEW_VALIDATION_NEXT_ACTION,
            redaction_notice: REDACTION_NOTICE,
        };
    }
    if context.has_output {
        return RunReceiptView {
            status_label: COMPLETED_STATUS_LABEL,
            output_label: OUTPUT_AVAILABLE_LABEL,
            validation_label: VALIDATION_CLEAN_LABEL,
            next_action: INSPECT_OUTPUT_NEXT_ACTION,
            redaction_notice: REDACTION_NOTICE,
        };
    }
    if context.has_loaded_pipeline {
        return RunReceiptView {
            status_label: LOADED_STATUS_LABEL,
            output_label: NO_OUTPUT_LABEL,
            validation_label: VALIDATION_NOT_CHECKED_LABEL,
            next_action: RUN_SAMPLE_NEXT_ACTION,
            redaction_notice: REDACTION_NOTICE,
        };
    }
    RunReceiptView {
        status_label: EMPTY_STATUS_LABEL,
        output_label: NO_OUTPUT_LABEL,
        validation_label: VALIDATION_NOT_CHECKED_LABEL,
        next_action: LOAD_SAMPLE_NEXT_ACTION,
        redaction_notice: REDACTION_NOTICE,
    }
}

pub fn explain_failure(kind: FirstUseFailureKind) -> FailureExplanation {
    match kind {
        FirstUseFailureKind::Unsupported => FailureExplanation {
            surface: "first-use action",
            category: "unsupported",
            message: "The requested starter action is outside the bounded dogfood surface.",
            next_action: "Choose the guided sample or import a supported local pipeline file.",
            support_boundary: SUPPORT_BOUNDARY,
        },
        FirstUseFailureKind::MalformedInput => FailureExplanation {
            surface: FILE_IMPORT_SURFACE,
            category: "malformed input",
            message: "The imported content could not be parsed as a supported Seaglass pipeline.",
            next_action: "Re-export the pipeline or start from the guided sample before retrying.",
            support_boundary: SUPPORT_BOUNDARY,
        },
        FirstUseFailureKind::MissingData => FailureExplanation {
            surface: WEB_RUNTIME_SURFACE,
            category: "missing data",
            message: "The pipeline has no loaded data for the selected node.",
            next_action: LOAD_SAMPLE_NEXT_ACTION,
            support_boundary: SUPPORT_BOUNDARY,
        },
        FirstUseFailureKind::Import => FailureExplanation {
            surface: FILE_IMPORT_SURFACE,
            category: "import failure",
            message: "The browser could not import the selected pipeline file.",
            next_action: IMPORT_NEXT_ACTION,
            support_boundary: SUPPORT_BOUNDARY,
        },
        FirstUseFailureKind::Execution => FailureExplanation {
            surface: WEB_RUNTIME_SURFACE,
            category: "execution failure",
            message: "The selected sample node failed during the existing web runtime execution path.",
            next_action: "Review the node error, keep the current pipeline unchanged, and rerun after fixing the input.",
            support_boundary: SUPPORT_BOUNDARY,
        },
        FirstUseFailureKind::Validation => FailureExplanation {
            surface: WEB_RUNTIME_SURFACE,
            category: "validation failure",
            message: "Validation produced findings for the sample run.",
            next_action: REVIEW_VALIDATION_NEXT_ACTION,
            support_boundary: SUPPORT_BOUNDARY,
        },
        FirstUseFailureKind::Export => FailureExplanation {
            surface: "browser export path",
            category: "export failure",
            message: "The browser could not export the selected output.",
            next_action: "Confirm a selected node has output, then retry the redacted export.",
            support_boundary: SUPPORT_BOUNDARY,
        },
    }
}

pub fn first_use_run_target_index(
    selected_node_id: Option<&str>,
    node_ids: &[String],
) -> Option<usize> {
    if let Some(selected_node_id) = selected_node_id {
        if let Some(index) = node_ids
            .iter()
            .position(|node_id| node_id == selected_node_id)
        {
            return Some(index);
        }
    }
    if node_ids.is_empty() {
        None
    } else {
        Some(FIRST_NODE_INDEX)
    }
}

#[component]
pub fn GuidedFirstUsePanel() -> Element {
    let (global_radio, command_history_radio) = crate::hooks::use_pipeline_radios_mut();
    let view_model = {
        let pipeline = global_radio.read();
        let context = first_use_context_from_pipeline(&pipeline);
        build_first_use_view_model(&context)
    };

    let mut load_sample_radio = global_radio;
    let load_guided_sample = move |_| {
        **load_sample_radio.write() = seaglass_runtime::export::with_sample_data();
    };

    let mut run_global_radio = global_radio;
    let mut run_history_radio = command_history_radio;
    let run_guided_sample = move |_| {
        let target_index = {
            let pipeline = run_global_radio.read();
            let node_ids: Vec<String> = pipeline
                .pipeline
                .iter()
                .map(|node| node.id.to_string())
                .collect();
            first_use_run_target_index(pipeline.selected_node_id.as_deref(), &node_ids)
        };
        let Some(index) = target_index else {
            tracing::warn!("Guided sample run requested without an eligible node");
            return;
        };
        if let Err(error) = crate::services::state::transform::apply(
            index,
            &mut run_global_radio,
            &mut run_history_radio,
        ) {
            tracing::error!("Guided sample run failed: {error}");
        }
    };

    rsx! {
        section {
            class: "first-use-panel",
            "data-testid": "first-use-panel",
            h3 { "{view_model.title}" }
            p { "{view_model.summary}" }
            p {
                class: "first-use-boundary",
                "data-testid": "first-use-support-boundary",
                "{view_model.support_boundary}"
            }
            div {
                class: "first-use-actions",
                for action in view_model.actions.iter() {
                    FirstUseActionCard {
                        action: *action,
                        load_guided_sample,
                        run_guided_sample,
                    }
                }
            }
            FirstUseReceipt { receipt: view_model.receipt }
            div {
                class: "first-use-failure-guide",
                "data-testid": "first-use-failure-guide",
                h4 { "If something fails" }
                for failure in view_model.failure_explainers.iter() {
                    article {
                        class: "first-use-failure",
                        "data-testid": "first-use-failure-{failure.category}",
                        strong { "{failure.category}: {failure.surface}" }
                        p { "{failure.message}" }
                        p { "Next: {failure.next_action}" }
                    }
                }
            }
        }
    }
}

#[component]
fn FirstUseActionCard(
    action: StarterAction,
    load_guided_sample: EventHandler<MouseEvent>,
    run_guided_sample: EventHandler<MouseEvent>,
) -> Element {
    let action_test_id = format!("first-use-action-{}", action.id);
    let control = action_control_for(&action);

    rsx! {
        article {
            class: "first-use-action-card",
            "data-testid": action_test_id,
            h4 { "{action.label}" }
            p { "Surface: {action.supported_surface}" }
            p { "Boundary: {action.unsupported_boundary}" }
            p { "Next: {action.next_step}" }
            match control.intent {
                FirstUseShellIntent::LoadGuidedSample => rsx! {
                    Button {
                        variant: ButtonVariant::Primary,
                        scale: ButtonSize::Medium,
                        testid: Some(control.test_id),
                        onclick: move |event| load_guided_sample.call(event),
                        "{control.label}"
                    }
                },
                FirstUseShellIntent::RunGuidedSample => rsx! {
                    Button {
                        variant: ButtonVariant::Primary,
                        scale: ButtonSize::Medium,
                        testid: Some(control.test_id),
                        onclick: move |event| run_guided_sample.call(event),
                        "{control.label}"
                    }
                },
                FirstUseShellIntent::ImportPipelineViaMenu => rsx! {
                    p {
                        class: "first-use-import-hint",
                        "data-testid": control.test_id,
                        "{control.label}"
                    }
                },
            }
        }
    }
}

#[component]
fn FirstUseReceipt(receipt: RunReceiptView) -> Element {
    rsx! {
        aside {
            class: "first-use-receipt",
            "data-testid": "first-use-receipt",
            h4 { "Guided run receipt" }
            p { "Status: {receipt.status_label}" }
            p { "Output: {receipt.output_label}" }
            p { "Validation: {receipt.validation_label}" }
            p { "Next: {receipt.next_action}" }
            p {
                class: "first-use-redaction-notice",
                "data-testid": "first-use-redaction-notice",
                "{receipt.redaction_notice}"
            }
        }
    }
}

fn has_loaded_pipeline(pipeline: &Pipeline) -> bool {
    pipeline.file_loaded || pipeline.pipeline.len() > EMPTY_NODE_COUNT
}

fn validation_error_count(pipeline: &Pipeline) -> u32 {
    pipeline
        .pipeline
        .iter()
        .filter_map(|node| node.validation_report.as_ref())
        .map(|report| u32::try_from(report.issue_counts().errors).unwrap_or(u32::MAX))
        .fold(0, u32::saturating_add)
}

fn common_failure_explainers() -> Vec<FailureExplanation> {
    vec![
        explain_failure(FirstUseFailureKind::MalformedInput),
        explain_failure(FirstUseFailureKind::MissingData),
        explain_failure(FirstUseFailureKind::Import),
        explain_failure(FirstUseFailureKind::Execution),
        explain_failure(FirstUseFailureKind::Validation),
        explain_failure(FirstUseFailureKind::Export),
        explain_failure(FirstUseFailureKind::Unsupported),
    ]
}

fn load_guided_sample_action() -> StarterAction {
    StarterAction {
        id: LOAD_SAMPLE_ACTION_ID,
        label: "Load repo-owned guided sample",
        kind: FirstUseActionKind::LoadGuidedSample,
        supported_surface: DOGFOOD_SURFACE,
        unsupported_boundary: SUPPORT_BOUNDARY,
        next_step: "Loads sample employee data with repo-owned validation rules.",
    }
}

fn run_guided_sample_action() -> StarterAction {
    StarterAction {
        id: RUN_SAMPLE_ACTION_ID,
        label: "Run the selected sample node",
        kind: FirstUseActionKind::RunGuidedSample,
        supported_surface: WEB_RUNTIME_SURFACE,
        unsupported_boundary: SUPPORT_BOUNDARY,
        next_step: "Executes through the existing browser pipeline runtime.",
    }
}

fn import_pipeline_action() -> StarterAction {
    StarterAction {
        id: IMPORT_PIPELINE_ACTION_ID,
        label: "Import a supported local pipeline",
        kind: FirstUseActionKind::ImportPipeline,
        supported_surface: FILE_IMPORT_SURFACE,
        unsupported_boundary: "Malformed files, unsupported examples, connectors, and public-production claims fail closed.",
        next_step: IMPORT_NEXT_ACTION,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SELECTED_NODE_ID: &str = "selected";
    const FIRST_NODE_ID: &str = "first";
    const SECOND_NODE_ID: &str = "second";
    const PRIMARY_ACTION_INDEX: usize = 0;
    const SECONDARY_ACTION_INDEX: usize = 1;
    const SELECTED_NODE_INDEX: usize = 1;
    const VALIDATION_FINDING_COUNT: u32 = 1;

    #[test]
    fn empty_context_offers_guided_sample_and_import_actions() {
        let context = FirstUseContext {
            has_loaded_pipeline: false,
            has_output: false,
            validation_error_count: NO_VALIDATION_ERRORS,
            is_running: false,
        };

        let actions = eligible_starter_actions(&context);

        assert_eq!(actions.len(), STARTER_ACTION_COUNT);
        assert_eq!(
            actions[PRIMARY_ACTION_INDEX].kind,
            FirstUseActionKind::LoadGuidedSample
        );
        assert_eq!(
            actions[SECONDARY_ACTION_INDEX].kind,
            FirstUseActionKind::ImportPipeline
        );
        assert!(
            actions[PRIMARY_ACTION_INDEX]
                .unsupported_boundary
                .contains("Internal dogfood")
        );
    }

    #[test]
    fn loaded_context_offers_run_and_import_actions() {
        let context = FirstUseContext {
            has_loaded_pipeline: true,
            has_output: false,
            validation_error_count: NO_VALIDATION_ERRORS,
            is_running: false,
        };

        let actions = eligible_starter_actions(&context);

        assert_eq!(actions.len(), STARTER_ACTION_COUNT);
        assert_eq!(
            actions[PRIMARY_ACTION_INDEX].kind,
            FirstUseActionKind::RunGuidedSample
        );
        assert_eq!(
            actions[SECONDARY_ACTION_INDEX].kind,
            FirstUseActionKind::ImportPipeline
        );
    }

    #[test]
    fn load_action_control_exports_button_intent() {
        let action = load_guided_sample_action();

        let control = action_control_for(&action);

        assert_eq!(control.kind, FirstUseControlKind::Button);
        assert_eq!(control.intent, FirstUseShellIntent::LoadGuidedSample);
        assert_eq!(control.test_id, LOAD_SAMPLE_BUTTON_TEST_ID);
        assert_eq!(control.label, LOAD_SAMPLE_BUTTON_LABEL);
    }

    #[test]
    fn flow_canvas_guidance_uses_shared_empty_context_action() {
        let context = FirstUseContext {
            has_loaded_pipeline: false,
            has_output: false,
            validation_error_count: NO_VALIDATION_ERRORS,
            is_running: false,
        };

        let guidance = first_use_surface_guidance(FirstUseSurfaceKind::FlowCanvas, &context);

        assert_eq!(guidance.test_id, FLOW_CANVAS_GUIDANCE_TEST_ID);
        assert_eq!(guidance.primary_action_label, LOAD_SAMPLE_BUTTON_LABEL);
        assert_eq!(guidance.primary_action_test_id, LOAD_SAMPLE_BUTTON_TEST_ID);
        assert_eq!(guidance.next_action, LOAD_SAMPLE_NEXT_ACTION);
        assert!(guidance.support_boundary.contains("Internal dogfood"));
    }

    #[test]
    fn no_data_guidance_uses_run_action_without_claiming_output() {
        let context = FirstUseContext {
            has_loaded_pipeline: true,
            has_output: false,
            validation_error_count: NO_VALIDATION_ERRORS,
            is_running: false,
        };

        let guidance = first_use_surface_guidance(FirstUseSurfaceKind::DataNoData, &context);

        assert_eq!(guidance.test_id, NO_DATA_GUIDANCE_TEST_ID);
        assert_eq!(guidance.primary_action_label, RUN_SAMPLE_BUTTON_LABEL);
        assert_eq!(guidance.primary_action_test_id, RUN_SAMPLE_BUTTON_TEST_ID);
        assert_eq!(guidance.next_action, RUN_SAMPLE_NEXT_ACTION);
        assert!(guidance.summary.contains("before claiming output"));
    }

    #[test]
    fn import_action_control_documents_absent_direct_handler() {
        let action = import_pipeline_action();

        let control = action_control_for(&action);

        assert_eq!(control.kind, FirstUseControlKind::Hint);
        assert_eq!(control.intent, FirstUseShellIntent::ImportPipelineViaMenu);
        assert_eq!(control.test_id, IMPORT_HINT_TEST_ID);
        assert!(control.label.contains("File → Import Pipeline"));
    }

    #[test]
    fn completed_context_builds_redacted_receipt() {
        let context = FirstUseContext {
            has_loaded_pipeline: true,
            has_output: true,
            validation_error_count: NO_VALIDATION_ERRORS,
            is_running: false,
        };

        let receipt = receipt_for_context(&context);

        assert_eq!(receipt.status_label, COMPLETED_STATUS_LABEL);
        assert_eq!(receipt.output_label, OUTPUT_AVAILABLE_LABEL);
        assert_eq!(receipt.validation_label, VALIDATION_CLEAN_LABEL);
        assert!(receipt.redaction_notice.contains("no raw document state"));
    }

    #[test]
    fn validation_findings_are_distinct_from_clean_completion() {
        let context = FirstUseContext {
            has_loaded_pipeline: true,
            has_output: true,
            validation_error_count: VALIDATION_FINDING_COUNT,
            is_running: false,
        };

        let receipt = receipt_for_context(&context);

        assert_eq!(receipt.status_label, VALIDATION_FINDINGS_STATUS_LABEL);
        assert_eq!(receipt.next_action, REVIEW_VALIDATION_NEXT_ACTION);
    }

    #[test]
    fn unsupported_failure_preserves_fail_closed_boundary() {
        let explanation = explain_failure(FirstUseFailureKind::Unsupported);

        assert_eq!(explanation.category, "unsupported");
        assert!(
            explanation
                .support_boundary
                .contains("does not claim public-production")
        );
        assert!(
            explanation
                .message
                .contains("outside the bounded dogfood surface")
        );
    }

    #[test]
    fn malformed_input_names_import_surface() {
        let explanation = explain_failure(FirstUseFailureKind::MalformedInput);

        assert_eq!(explanation.surface, FILE_IMPORT_SURFACE);
        assert_eq!(explanation.category, "malformed input");
        assert!(explanation.next_action.contains("guided sample"));
    }

    #[test]
    fn missing_data_failure_names_runtime_surface() {
        let explanation = explain_failure(FirstUseFailureKind::MissingData);

        assert_eq!(explanation.surface, WEB_RUNTIME_SURFACE);
        assert_eq!(explanation.category, "missing data");
        assert_eq!(explanation.next_action, LOAD_SAMPLE_NEXT_ACTION);
    }

    #[test]
    fn run_target_prefers_selected_node() {
        let node_ids = vec![FIRST_NODE_ID.to_string(), SELECTED_NODE_ID.to_string()];

        let actual = first_use_run_target_index(Some(SELECTED_NODE_ID), &node_ids)
            .expect("selected node should resolve");

        assert_eq!(actual, SELECTED_NODE_INDEX);
    }

    #[test]
    fn run_target_falls_back_to_first_node() {
        let node_ids = vec![FIRST_NODE_ID.to_string(), SECOND_NODE_ID.to_string()];

        let actual = first_use_run_target_index(Some(SELECTED_NODE_ID), &node_ids)
            .expect("first node should resolve");

        assert_eq!(actual, FIRST_NODE_INDEX);
    }

    #[test]
    fn run_target_rejects_empty_node_list() {
        let node_ids = Vec::new();

        let actual = first_use_run_target_index(Some(SELECTED_NODE_ID), &node_ids);

        assert!(actual.is_none());
    }

    #[test]
    fn pipeline_context_detects_empty_default_pipeline() {
        let pipeline = Pipeline::default();

        let context = first_use_context_from_pipeline(&pipeline);

        assert!(!context.has_loaded_pipeline);
        assert!(!context.has_output);
        assert_eq!(context.validation_error_count, NO_VALIDATION_ERRORS);
    }
}
