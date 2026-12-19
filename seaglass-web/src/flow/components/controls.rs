//! Flow controls component for zoom and pan.

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_display_model::node_templates::{self, NodeTemplateRecord};
use seaglass_kernel::pipeline::input::InputSource;
use seaglass_types::pipeline::{Node, NodeExecutionState, Pipeline};
use seaglass_ui_model::flow::controls_model::{self, FlowControlsNodeView, FlowViewport};
use seaglass_ui_model::flow::navigation::{
    self, DependencyDirection, FlowNavigationNodeView, MinimapNodeProjection, NavigationActionPlan,
    NavigationDiagnostic, NavigationEdge, NavigationSearchResult, NavigationStatusFilter,
    NodeNavigationStatus,
};
use seaglass_ui_model::flow::types::UiPoint;
use seaglass_viewmodel::display::demo_mode_logic;

mod view;

const NAVIGATION_MINIMAP_WIDTH_PX: f32 = 160.0;
const NAVIGATION_MINIMAP_HEIGHT_PX: f32 = 120.0;
const NAVIGATION_KIND_SOURCE: &str = "Source";
const NAVIGATION_KIND_FILE: &str = "File";
const NAVIGATION_KIND_SPLIT: &str = "Split";
const NAVIGATION_KIND_TRANSFORM: &str = "Transform";

struct PipelineControlNode<'a> {
    node: &'a Node,
}

impl FlowControlsNodeView for PipelineControlNode<'_> {
    fn flow_controls_position(&self) -> Option<UiPoint> {
        self.node
            .position
            .as_ref()
            .map(|position| UiPoint::new(position.x, position.y))
    }
}

impl FlowNavigationNodeView for PipelineControlNode<'_> {
    fn navigation_id(&self) -> &str {
        &self.node.id
    }

    fn navigation_label(&self) -> &str {
        &self.node.name
    }

    fn navigation_kind(&self) -> &str {
        navigation_kind(self.node)
    }

    fn navigation_status(&self) -> Option<NodeNavigationStatus> {
        Some(navigation_status(self.node))
    }

    fn navigation_position(&self) -> Option<UiPoint> {
        self.flow_controls_position()
    }
}

fn navigation_kind(node: &Node) -> &str {
    if let Some(transformation) = node.transformations.first() {
        return transformation.type_name.as_str();
    }

    match &node.input_source {
        InputSource::Original => NAVIGATION_KIND_SOURCE,
        InputSource::File => NAVIGATION_KIND_FILE,
        InputSource::NodeUnmatched(_) => NAVIGATION_KIND_SPLIT,
        InputSource::Node(_) => NAVIGATION_KIND_TRANSFORM,
    }
}

fn navigation_status(node: &Node) -> NodeNavigationStatus {
    if node.dirty {
        return NodeNavigationStatus::Dirty;
    }

    match &node.execution_state {
        NodeExecutionState::Idle => NodeNavigationStatus::Idle,
        NodeExecutionState::Running => NodeNavigationStatus::Running,
        NodeExecutionState::Completed => NodeNavigationStatus::Completed,
        NodeExecutionState::Cached => NodeNavigationStatus::Cached,
        NodeExecutionState::Error(_) => NodeNavigationStatus::Error,
    }
}

fn control_node_views(nodes: &[Node]) -> Vec<PipelineControlNode<'_>> {
    nodes
        .iter()
        .map(|node| PipelineControlNode { node })
        .collect()
}

fn reset_view_state(state: &mut crate::flow::state::VisualGraphState) {
    controls_model::apply_view_transform(state, controls_model::reset_view_transform());
}

fn fit_view_to_nodes(
    state: &mut crate::flow::state::VisualGraphState,
    nodes: &[Node],
) {
    let node_views = control_node_views(nodes);
    let transform = controls_model::fit_view_transform(
        &node_views,
        FlowViewport {
            width: state.canvas_width,
            height: state.canvas_height,
        },
    );
    controls_model::apply_view_transform(state, transform);
}

fn navigation_viewport(state: &crate::flow::state::VisualGraphState) -> FlowViewport {
    FlowViewport {
        width: state.canvas_width,
        height: state.canvas_height,
    }
}

fn minimap_viewport() -> FlowViewport {
    FlowViewport {
        width: NAVIGATION_MINIMAP_WIDTH_PX,
        height: NAVIGATION_MINIMAP_HEIGHT_PX,
    }
}

fn navigation_edges(nodes: &[Node]) -> Vec<NavigationEdge> {
    let mut edges = Vec::new();
    for node in nodes {
        let inputs = std::iter::once((
            &node.input_source,
            seaglass_kernel::editor::PortRole::PrimaryInput,
        )).chain(node.join_source.as_ref().map(|source| (
            source,
            seaglass_kernel::editor::PortRole::JoinInput,
        )));
        for (input, target_role) in inputs {
            if let Some(source_id) = input.get_node_id() {
                let source_role = if input.is_unmatched() {
                    seaglass_kernel::editor::PortRole::UnmatchedOutput
                } else {
                    seaglass_kernel::editor::PortRole::MatchedOutput
                };
                if crate::flow::events::port_available(node, target_role)
                    && nodes.iter().any(|source| source.id == source_id
                        && crate::flow::events::port_available(source, source_role)) {
                    edges.push(NavigationEdge::new(source_id, node.id.to_string()));
                }
            }
        }
    }
    edges
}

fn navigation_search_results(
    nodes: &[Node],
    query: &str,
    filter: NavigationStatusFilter,
) -> Vec<NavigationSearchResult> {
    let node_views = control_node_views(nodes);
    navigation::search_nodes(&node_views, query, filter)
}

fn navigation_minimap_nodes(
    nodes: &[Node],
    filter: NavigationStatusFilter,
) -> Vec<MinimapNodeProjection> {
    let node_views = control_node_views(nodes);
    match navigation::project_minimap(&node_views, minimap_viewport(), filter) {
        Ok(projection) => projection.nodes,
        Err(error) => {
            tracing::info!("Node navigation minimap unavailable: {error:?}");
            Vec::new()
        }
    }
}

fn plan_node_jump(
    state: &crate::flow::state::VisualGraphState,
    nodes: &[Node],
    target_id: &str,
    filter: NavigationStatusFilter,
) -> NavigationActionPlan {
    let node_views = control_node_views(nodes);
    navigation::plan_jump_to_node(
        &node_views,
        target_id,
        filter,
        navigation_viewport(state),
        state.zoom,
    )
}

fn plan_dependency_jump(
    state: &crate::flow::state::VisualGraphState,
    pipeline: &Pipeline,
    direction: DependencyDirection,
    filter: NavigationStatusFilter,
) -> NavigationActionPlan {
    let Some(selected_id) = pipeline.selected_node_id.as_deref() else {
        return NavigationActionPlan::NoOp {
            diagnostic: NavigationDiagnostic::NoDependencyTarget {
                node_id: String::new(),
                direction,
            },
        };
    };
    let node_views = control_node_views(&pipeline.pipeline);
    let edges = navigation_edges(&pipeline.pipeline);
    navigation::plan_dependency_jump(navigation::DependencyJumpRequest {
        nodes: &node_views,
        edges: &edges,
        node_id: selected_id,
        direction,
        filter,
        viewport: navigation_viewport(state),
        zoom: state.zoom,
    })
}

fn apply_navigation_plan(
    state: &mut crate::flow::state::VisualGraphState,
    pipeline: &mut Pipeline,
    plan: NavigationActionPlan,
) {
    match plan {
        NavigationActionPlan::FocusNode { node_id, transform } => {
            if pipeline.select_node(&node_id) {
                controls_model::apply_view_transform(state, transform);
            } else {
                tracing::info!("Node navigation target disappeared before focus: {node_id}");
            }
        }
        NavigationActionPlan::NoOp { diagnostic } => {
            tracing::info!("Node navigation no-op: {diagnostic:?}");
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct RunButtonState {
    can_run: bool,
    run_label: &'static str,
}

#[derive(Clone, PartialEq)]
pub(super) struct DemoControlModels {
    evidence_summary: seaglass_viewmodel::display::pipeline_run_logic::DemoOperatorEvidenceSummary,
    guide: demo_mode_logic::DemoGuideModel,
    data_story: demo_mode_logic::DemoDataStoryModel,
    evidence_bundle: demo_mode_logic::DemoEvidenceBundle,
    share_url: String,
}

const TRUE_E2E_DEMO_FIXTURE_ID: &str = "true-e2e-demo";
const TRUE_E2E_DEMO_INPUT_PATH: &str = "examples/true-e2e-demo/input.csv";
const TRUE_E2E_DEMO_INPUT_SUFFIX: &str = "true-e2e-demo/input.csv";
const TRUE_E2E_DEMO_SHARE_QUERY: &str = "?seaglass_demo=true";
const TRUE_E2E_DEMO_COMPLETE_RUN_STATE: &str = "complete";
const TRUE_E2E_DEMO_MISSING_RUN_STATE: &str = "missing";
const DEMO_BUNDLE_FILENAME_PREFIX: &str = "true-e2e-demo-evidence";
const DEMO_BUNDLE_FILENAME_EXTENSION: &str = "json";
const DEMO_BUNDLE_CLAIMS: &[&str] = &[
    "local-fixture",
    "execution",
    "validation",
    "export",
    "reload",
];

fn pipeline_node_count(pipeline: &Pipeline) -> Option<u64> {
    match u64::try_from(pipeline.pipeline.len()) {
        Ok(node_count) => Some(node_count),
        Err(_) => {
            tracing::error!("Pipeline node count does not fit in u64");
            None
        }
    }
}

fn elapsed_millis(start: crate::time::MergeInstant) -> u64 {
    match u64::try_from(start.elapsed().as_millis()) {
        Ok(elapsed_ms) => elapsed_ms,
        Err(_) => {
            tracing::error!("Pipeline run elapsed millis overflowed u64");
            0
        }
    }
}

fn derive_run_button_state(pipeline: &Pipeline) -> RunButtonState {
    let is_any_running =
        seaglass_viewmodel::display::pipeline_run_logic::any_node_running(&pipeline.pipeline);
    let can_run = match pipeline_node_count(pipeline) {
        Some(node_count) => seaglass_viewmodel::display::pipeline_run_logic::can_run_pipeline(
            pipeline.file_loaded,
            node_count,
            is_any_running,
        ),
        None => false,
    };
    RunButtonState {
        can_run,
        run_label: seaglass_viewmodel::display::pipeline_run_logic::run_button_label(
            is_any_running,
        ),
    }
}

fn execution_error_state(
    pipeline: &Pipeline,
) -> Option<seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState> {
    pipeline
        .pipeline
        .iter()
        .enumerate()
        .find(|(_, node)| node.execution_state.is_error())
        .map(|(failed_step, node)| {
            seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Error {
                failed_step,
                step_name: node.name.clone(),
                error_message: node
                    .execution_state
                    .error_message()
                    .unwrap_or("Unknown error")
                    .to_string(),
                failure_receipt: None,
            }
        })
}

fn execution_success_state(
    pipeline: &Pipeline,
    duration_ms: u64,
) -> seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState {
    let output_rows = pipeline
        .pipeline
        .last()
        .and_then(|node| node.output_df.as_ref())
        .map(|data_frame| data_frame.height())
        .unwrap_or(0);
    seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Success {
        duration_ms,
        output_rows,
    }
}

fn derive_execution_state(
    result: crate::commands::CommandResult,
    pipeline: &Pipeline,
    elapsed_ms: u64,
) -> seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState {
    match result {
        Ok(()) => {
            let summary = seaglass_viewmodel::display::pipeline_run_logic::summarize_execution(
                &pipeline.pipeline,
            );
            if summary.errored > 0 {
                execution_error_state(pipeline)
                    .unwrap_or_else(|| execution_success_state(pipeline, elapsed_ms))
            } else {
                execution_success_state(pipeline, elapsed_ms)
            }
        }
        Err(error) => {
            tracing::error!("Pipeline run failed: {error}");
            seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Error {
                failed_step: 0,
                step_name: String::new(),
                error_message: error.to_string(),
                failure_receipt: None,
            }
        }
    }
}

fn is_true_e2e_demo_pipeline(pipeline: &Pipeline) -> bool {
    pipeline
        .metadata
        .description
        .contains(seaglass_runtime::export::TRUE_E2E_DEMO_TITLE)
        || pipeline.io.input_files().iter().any(|path| {
            path.ends_with(TRUE_E2E_DEMO_INPUT_PATH) || path.ends_with(TRUE_E2E_DEMO_INPUT_SUFFIX)
        })
}

fn demo_processed_rows(
    exec_state: &seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState,
) -> Option<usize> {
    match exec_state {
        seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Success {
            output_rows,
            ..
        } => Some(*output_rows),
        _ => None,
    }
}

fn is_demo_run_failed(
    exec_state: &seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState,
) -> bool {
    matches!(
        exec_state,
        seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Error { .. }
    )
}

fn demo_output_available(pipeline: &Pipeline) -> bool {
    pipeline
        .pipeline
        .last()
        .and_then(|node| node.output_df.as_ref())
        .is_some()
}

fn demo_evidence_summary_from_facts(
    completed: bool,
    processed_rows: Option<usize>,
    output_available: bool,
) -> Option<seaglass_viewmodel::display::pipeline_run_logic::DemoOperatorEvidenceSummary> {
    seaglass_viewmodel::display::pipeline_run_logic::demo_operator_evidence_summary(
        seaglass_viewmodel::display::pipeline_run_logic::DemoOperatorEvidenceFacts {
            title: seaglass_runtime::export::TRUE_E2E_DEMO_TITLE,
            local_fixture: true,
            completed,
            processed_rows,
            validation_issues: Some(
                seaglass_runtime::export::TRUE_E2E_DEMO_EXPECTED_VALIDATION_ISSUES,
            ),
            output_available,
            export_available: completed,
            report_available: false,
            receipt_kind: None,
        },
    )
    .ok()
}

fn demo_story_highlight_facts(
    story: &seaglass_runtime::export::TrueE2eDemoStoryFacts,
) -> Vec<demo_mode_logic::DemoStoryHighlightFact<'_>> {
    story
        .highlights
        .iter()
        .map(|highlight| demo_mode_logic::DemoStoryHighlightFact {
            field: highlight.field,
            before: highlight.before,
            after: highlight.after,
            explanation: highlight.explanation,
        })
        .collect()
}

fn demo_story_callout_fact(
    story: &seaglass_runtime::export::TrueE2eDemoStoryFacts,
) -> demo_mode_logic::DemoValidationCalloutFact<'_> {
    demo_mode_logic::DemoValidationCalloutFact {
        title: story.validation_callout.title,
        field: story.validation_callout.field,
        message: story.validation_callout.message,
    }
}

fn demo_data_story_for_run(
    completed: bool,
    processed_rows: Option<usize>,
) -> demo_mode_logic::DemoDataStoryModel {
    let story = seaglass_runtime::export::true_e2e_demo_story_facts();
    let highlights = demo_story_highlight_facts(&story);
    let callout = demo_story_callout_fact(&story);
    demo_mode_logic::demo_data_story_model(demo_mode_logic::DemoDataStoryFacts {
        run_completed: completed,
        input_label: story.input_label,
        output_label: story.output_label,
        input_rows: story.input_rows,
        output_rows: processed_rows,
        preview_budget: story.preview_budget,
        highlights: &highlights,
        validation_callout: Some(callout),
    })
}

fn demo_guide_for_run(
    completed: bool,
    run_failed: bool,
    output_available: bool,
) -> demo_mode_logic::DemoGuideModel {
    demo_mode_logic::demo_guide_model(demo_mode_logic::DemoGuideFacts {
        fixture_loaded: true,
        input_inspected: true,
        run_completed: completed,
        run_failed,
        validation_available: completed,
        export_available: completed,
        evidence_available: output_available,
        reload_verified: false,
        reload_mismatch: false,
    })
}

fn demo_evidence_bundle_for_run(
    completed: bool,
    processed_rows: Option<usize>,
    output_available: bool,
) -> Option<demo_mode_logic::DemoEvidenceBundle> {
    let run_state = if completed {
        TRUE_E2E_DEMO_COMPLETE_RUN_STATE
    } else {
        TRUE_E2E_DEMO_MISSING_RUN_STATE
    };
    demo_mode_logic::demo_evidence_bundle(demo_mode_logic::DemoEvidenceBundleFacts {
        fixture_id: TRUE_E2E_DEMO_FIXTURE_ID,
        title: seaglass_runtime::export::TRUE_E2E_DEMO_TITLE,
        run_state,
        processed_rows,
        validation_issues: Some(seaglass_runtime::export::TRUE_E2E_DEMO_EXPECTED_VALIDATION_ISSUES),
        output_available,
        export_available: completed,
        report_available: false,
        receipt_kind: None,
        claims: DEMO_BUNDLE_CLAIMS,
        diagnostic: None,
    })
    .ok()
}

fn demo_control_models_for_pipeline(
    pipeline: &Pipeline,
    exec_state: &seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState,
) -> Option<DemoControlModels> {
    if !is_true_e2e_demo_pipeline(pipeline) {
        return None;
    }

    let processed_rows = demo_processed_rows(exec_state);
    let completed = processed_rows.is_some();
    let output_available = demo_output_available(pipeline);
    let evidence_summary =
        demo_evidence_summary_from_facts(completed, processed_rows, output_available)?;
    let evidence_bundle =
        demo_evidence_bundle_for_run(completed, processed_rows, output_available)?;

    Some(DemoControlModels {
        evidence_summary,
        guide: demo_guide_for_run(completed, is_demo_run_failed(exec_state), output_available),
        data_story: demo_data_story_for_run(completed, processed_rows),
        evidence_bundle,
        share_url: demo_share_url(),
    })
}

fn demo_bundle_filename(timestamp: &str) -> String {
    format!("{DEMO_BUNDLE_FILENAME_PREFIX}-{timestamp}.{DEMO_BUNDLE_FILENAME_EXTENSION}")
}

#[cfg(target_arch = "wasm32")]
fn demo_share_url() -> String {
    match browser_demo_share_url() {
        Some(url) => url,
        None => TRUE_E2E_DEMO_SHARE_QUERY.to_string(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn demo_share_url() -> String {
    TRUE_E2E_DEMO_SHARE_QUERY.to_string()
}

#[cfg(target_arch = "wasm32")]
fn browser_demo_share_url() -> Option<String> {
    let location = web_sys::window()?.location();
    let origin = location.origin().ok()?;
    let pathname = location.pathname().ok()?;
    if origin.trim().is_empty() {
        return None;
    }
    Some(format!("{origin}{pathname}{TRUE_E2E_DEMO_SHARE_QUERY}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_DURATION_MS: u64 = 25;

    fn success_state() -> seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState {
        seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Success {
            duration_ms: TEST_DURATION_MS,
            output_rows: seaglass_runtime::export::TRUE_E2E_DEMO_ROW_COUNT,
        }
    }

    #[test]
    fn demo_models_are_absent_for_non_demo_pipeline() {
        let pipeline = Pipeline::new();
        let state = seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Idle;

        let models = demo_control_models_for_pipeline(&pipeline, &state);

        assert!(models.is_none());
    }

    #[test]
    fn demo_models_show_missing_states_before_run() {
        let pipeline = seaglass_runtime::export::with_true_e2e_demo_data();
        let state = seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Idle;

        let models = demo_control_models_for_pipeline(&pipeline, &state)
            .expect("true E2E demo pipeline should produce demo models");

        assert_eq!(
            models.evidence_summary.completion_status,
            "Missing evidence"
        );
        assert_eq!(
            models.evidence_bundle.manifest.run_state,
            TRUE_E2E_DEMO_MISSING_RUN_STATE
        );
        assert!(matches!(
            models.data_story.state,
            demo_mode_logic::DemoDataStoryState::Unavailable { .. }
        ));
        assert_eq!(models.share_url, TRUE_E2E_DEMO_SHARE_QUERY);
    }

    #[test]
    fn demo_models_include_bundle_and_story_after_success() {
        let pipeline = seaglass_runtime::export::with_true_e2e_demo_data();
        let state = success_state();

        let models = demo_control_models_for_pipeline(&pipeline, &state)
            .expect("successful true E2E demo should produce demo models");
        let parsed: serde_json::Value = serde_json::from_str(&models.evidence_bundle.export_json)
            .expect("bundle action data should be parseable JSON");

        assert_eq!(models.evidence_summary.completion_status, "Complete");
        assert_eq!(
            models.evidence_bundle.manifest.run_state,
            TRUE_E2E_DEMO_COMPLETE_RUN_STATE
        );
        assert!(matches!(
            models.data_story.state,
            demo_mode_logic::DemoDataStoryState::Available
        ));
        assert!(models
            .data_story
            .highlights
            .iter()
            .any(|highlight| highlight.field == "name"));
        assert_eq!(parsed["manifest"]["fixture_id"], TRUE_E2E_DEMO_FIXTURE_ID);
        assert_eq!(parsed["fingerprint"], models.evidence_bundle.fingerprint);
    }
}

/// Flow controls component for zoom, pan, and pipeline execution.
#[component]
pub fn FlowControls(
    mut visual_state: Signal<crate::flow::state::VisualGraphState>,
    #[props(default)] nodes: ReadSignal<Vec<Node>>,
    mut global_radio: Radio<Pipeline, crate::models::DataChannel>,
    mut command_history_radio: Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
) -> Element {
    let navigation_query = use_signal(String::new);
    let navigation_filter = use_signal(|| NavigationStatusFilter::Any);
    let template_query = use_signal(String::new);

    let zoom_in = {
        let mut visual_state = visual_state;
        move |_| {
            let mut state = visual_state.write();
            state.zoom = controls_model::zoom_in_value(state.zoom);
        }
    };
    let zoom_out = {
        let mut visual_state = visual_state;
        move |_| {
            let mut state = visual_state.write();
            state.zoom = controls_model::zoom_out_value(state.zoom);
        }
    };
    let reset_view = {
        let mut visual_state = visual_state;
        move |_| reset_view_state(&mut visual_state.write())
    };
    let fit_to_content = {
        let mut visual_state = visual_state;
        move |_| fit_view_to_nodes(&mut visual_state.write(), &nodes())
    };
    let zoom_percent = controls_model::zoom_percent(visual_state().zoom);
    let mut exec_state =
        use_signal(seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::default);
    let exec_state_value = exec_state();
    let exec_status_text =
        seaglass_viewmodel::display::pipeline_run_logic::format_execution_status(&exec_state_value);
    let (run_state, demo_models) = {
        let pipeline_snapshot = global_radio.read();
        (
            derive_run_button_state(&pipeline_snapshot),
            demo_control_models_for_pipeline(&pipeline_snapshot, &exec_state_value),
        )
    };
    let on_run = {
        let mut run_radio = global_radio;
        let mut run_history_radio = command_history_radio;
        move |_| {
            let _idle_guard = crate::services::app_idle_service::begin_pipeline_execution();
            let start = crate::time::merge_instant();
            let command = Box::new(
                seaglass_viewmodel::commands::run_pipeline_command::RunPipelineCommand::new_at(
                    crate::time::command_timestamp(),
                    Box::new(seaglass_viewmodel::adapters::execution::RuntimeAdapter),
                ),
            );
            let result =
                crate::commands::execute_command(command, &mut run_radio, &mut run_history_radio);
            let elapsed_ms = elapsed_millis(start);
            let pipeline = run_radio.read();
            exec_state.set(derive_execution_state(result, &pipeline, elapsed_ms));
        }
    };
    let on_demo_reset = {
        let mut reset_radio = global_radio;
        move |_| {
            let mut pipeline = reset_radio.write();
            **pipeline = seaglass_runtime::export::with_true_e2e_demo_data();
            exec_state
                .set(seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Idle);
        }
    };
    let on_demo_copy_summary = {
        let summary = demo_models
            .as_ref()
            .map(|models| models.evidence_bundle.copy_summary.clone())
            .unwrap_or_default();
        move |_| {
            if !summary.is_empty() {
                crate::services::clipboard_service::copy_to_clipboard(&summary);
            }
        }
    };
    let on_demo_copy_url = {
        let share_url = demo_models
            .as_ref()
            .map(|models| models.share_url.clone())
            .unwrap_or_default();
        move |_| {
            if !share_url.is_empty() {
                crate::services::clipboard_service::copy_to_clipboard(&share_url);
            }
        }
    };
    let on_demo_download_bundle = {
        let bundle_json = demo_models
            .as_ref()
            .map(|models| models.evidence_bundle.export_json.clone())
            .unwrap_or_default();
        move |_| {
            if bundle_json.is_empty() {
                return;
            }
            let timestamp = crate::time::filename_timestamp();
            let filename = demo_bundle_filename(&timestamp);
            if let Err(error) = crate::services::download_facade::download_text(
                crate::services::download_facade::DownloadRequest {
                    filename: &filename,
                    content: &bundle_json,
                },
            ) {
                tracing::error!("Failed to download demo evidence bundle: {error}");
            }
        }
    };
    let on_navigation_query = {
        let mut navigation_query = navigation_query;
        move |query: String| navigation_query.set(query)
    };
    let on_template_query = {
        let mut template_query = template_query;
        move |query: String| template_query.set(query)
    };
    let on_add_template_node = {
        let mut global_radio = global_radio;
        let mut command_history_radio = command_history_radio;
        move |template_id: String| {
            if let Err(error) = crate::services::state::node::add_template_with_commands(
                &template_id,
                &mut command_history_radio,
                &mut global_radio,
            ) {
                tracing::error!("Failed to add node template {template_id}: {error}");
            }
        }
    };
    let on_navigation_filter_all = {
        let mut navigation_filter = navigation_filter;
        move |_| navigation_filter.set(NavigationStatusFilter::Any)
    };
    let on_navigation_filter_running = {
        let mut navigation_filter = navigation_filter;
        move |_| navigation_filter.set(NavigationStatusFilter::Only(NodeNavigationStatus::Running))
    };
    let on_navigation_filter_completed = {
        let mut navigation_filter = navigation_filter;
        move |_| {
            navigation_filter.set(NavigationStatusFilter::Only(
                NodeNavigationStatus::Completed,
            ));
        }
    };
    let on_navigation_filter_error = {
        let mut navigation_filter = navigation_filter;
        move |_| navigation_filter.set(NavigationStatusFilter::Only(NodeNavigationStatus::Error))
    };
    let on_navigation_jump_node = {
        let mut visual_state = visual_state;
        let mut global_radio = global_radio;
        move |node_id: String| {
            let plan = {
                let state = visual_state();
                let pipeline = global_radio.read();
                plan_node_jump(&state, &pipeline.pipeline, &node_id, navigation_filter())
            };
            let mut state = visual_state.write();
            let mut pipeline = global_radio.write();
            apply_navigation_plan(&mut state, &mut pipeline, plan);
        }
    };
    let on_navigation_jump_upstream = {
        let mut visual_state = visual_state;
        let mut global_radio = global_radio;
        move |_| {
            let plan = {
                let state = visual_state();
                let pipeline = global_radio.read();
                plan_dependency_jump(
                    &state,
                    &pipeline,
                    DependencyDirection::Upstream,
                    navigation_filter(),
                )
            };
            let mut state = visual_state.write();
            let mut pipeline = global_radio.write();
            apply_navigation_plan(&mut state, &mut pipeline, plan);
        }
    };
    let on_navigation_jump_downstream = {
        let mut visual_state = visual_state;
        let mut global_radio = global_radio;
        move |_| {
            let plan = {
                let state = visual_state();
                let pipeline = global_radio.read();
                plan_dependency_jump(
                    &state,
                    &pipeline,
                    DependencyDirection::Downstream,
                    navigation_filter(),
                )
            };
            let mut state = visual_state.write();
            let mut pipeline = global_radio.write();
            apply_navigation_plan(&mut state, &mut pipeline, plan);
        }
    };
    let navigation_nodes = nodes();
    let navigation_query_value = navigation_query();
    let navigation_filter_value = navigation_filter();
    let template_query_value = template_query();
    let template_results: Vec<NodeTemplateRecord> = node_templates::search_node_templates(
        &template_query_value,
        &node_templates::node_template_catalog(),
    );
    let navigation_results = navigation_search_results(
        &navigation_nodes,
        &navigation_query_value,
        navigation_filter_value,
    );
    let navigation_minimap = navigation_minimap_nodes(&navigation_nodes, navigation_filter_value);

    rsx! {
        view::ControlsPanel {
            zoom_percent,
            run_state,
            exec_state: exec_state_value,
            exec_status_text,
            demo_models,
            navigation_query: navigation_query_value,
            navigation_filter: navigation_filter_value,
            navigation_results,
            navigation_minimap,
            template_query: template_query_value,
            template_results,
            zoom_in,
            zoom_out,
            reset_view,
            fit_to_content,
            on_run,
            on_demo_reset,
            on_demo_copy_summary,
            on_demo_copy_url,
            on_demo_download_bundle,
            on_navigation_query,
            on_navigation_filter_all,
            on_navigation_filter_running,
            on_navigation_filter_completed,
            on_navigation_filter_error,
            on_navigation_jump_node,
            on_navigation_jump_upstream,
            on_navigation_jump_downstream,
            on_template_query,
            on_add_template_node,
        }
    }
}
