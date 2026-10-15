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
        if let Some(source_id) = node.input_source.get_node_id() {
            edges.push(NavigationEdge::new(source_id, node.id.clone()));
        }
        if let Some(source_id) = node
            .join_source
            .as_ref()
            .and_then(|source| source.get_node_id())
        {
            edges.push(NavigationEdge::new(source_id, node.id.clone()));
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
    let run_state = derive_run_button_state(&global_radio.read());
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
