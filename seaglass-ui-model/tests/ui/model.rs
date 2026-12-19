#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::numeric_units,
        reason = "UI model integration test keeps broad fixture matrix and ordinal counts together"
    )
)]
type ActionItem = seaglass_ui_model::ui_actions::ActionItem;
type Cell<T> = std::cell::Cell<T>;
type FlowNodeView<'a> = seaglass_ui_model::flow::interactions::FlowNodeView<'a>;
type NodeOrdinal = seaglass_ui_model::flow::types::NodeOrdinal;
type PortKind = seaglass_ui_model::flow::types::PortKind;
type PortRef = seaglass_ui_model::flow::types::PortRef;
type GraphNodeIndex = seaglass_ui_model::flow::types::GraphNodeIndex;
type KeyBindings = seaglass_ui_model::keybindings::KeyBindings;
type KeyEvent = seaglass_ui_model::keybindings::KeyEvent;
type KeyboardAction = seaglass_ui_model::keybindings::KeyboardAction;
type LayoutNode = seaglass_ui_model::flow::node_layout::LayoutNode;
type Notification = seaglass_ui_model::notifications::Notification;
type NotificationLevel = seaglass_ui_model::notifications::NotificationLevel;
type PipelineUiState = seaglass_ui_model::PipelineUiState;
type Rc<T> = std::rc::Rc<T>;
type UiPoint = seaglass_ui_model::flow::types::UiPoint;
type VisualGraphState = seaglass_ui_model::flow::state::VisualGraphState;

const TEST_NOTIFICATION_ID: u32 = 7;
const CUSTOM_DURATION_MS: u64 = 42;
const DEFAULT_SUCCESS_DURATION_MS: u64 = 3_000;
const NODE_A_X: f32 = 100.0;
const NODE_A_Y: f32 = 100.0;
const NODE_B_X: f32 = 400.0;
const NODE_B_Y: f32 = 100.0;
const NODE_WIDTH: f32 = 200.0;
const NODE_CENTER_Y_OFFSET: f32 = 40.0;
const OUTSIDE_X: f32 = 50.0;
const OUTSIDE_Y: f32 = 50.0;
const GRID_SECOND_NODE_X: f32 = 250.0;
const DEFAULT_LAYOUT_Y: f32 = 100.0;
const PAN_X: f32 = 30.0;
const PAN_Y: f32 = -20.0;
const ZOOM: f32 = 1.5;
const DEFAULT_COORDINATE: f32 = 0.0;
const DEFAULT_CANVAS_WIDTH: f32 = 800.0;
const DEFAULT_CANVAS_HEIGHT: f32 = 600.0;
const SELECTED_NODE_ID: &str = "node_selected";
const SOURCE_ORDINAL: u32 = 0;
const TARGET_ORDINAL: u32 = 1;
const INVALID_NODE_ORDINAL: u32 = 2;

#[test]
fn notification_constructor_preserves_fields() {
    let notification = Notification::new(
        TEST_NOTIFICATION_ID,
        "loaded".to_string(),
        NotificationLevel::Success,
        CUSTOM_DURATION_MS,
    );

    assert_eq!(notification.id, TEST_NOTIFICATION_ID);
    assert_eq!(notification.message, "loaded");
    assert_eq!(notification.level, NotificationLevel::Success);
    assert_eq!(notification.duration, CUSTOM_DURATION_MS);
}

#[test]
fn notification_success_uses_default_duration() {
    let notification = Notification::success(TEST_NOTIFICATION_ID, "saved".to_string());

    assert_eq!(notification.level, NotificationLevel::Success);
    assert_eq!(notification.duration, DEFAULT_SUCCESS_DURATION_MS);
}

#[test]
fn default_keybindings_map_arrow_key_to_move_up() {
    let bindings = KeyBindings::from_constants();
    let event = KeyEvent::new("ArrowUp", false, false, false, false);

    assert_eq!(bindings.get_table_action(&event), KeyboardAction::MoveUp);
}

#[test]
fn unmatched_keybinding_returns_none_action() {
    let bindings = KeyBindings::from_constants();
    let event = KeyEvent::new("Unmapped", false, false, false, false);

    assert_eq!(bindings.get_table_action(&event), KeyboardAction::None);
}

#[test]
fn shortcuts_owner_module_preserves_keybindings_export() {
    let owner_bindings = seaglass_ui_model::shortcuts::KeyBindings::from_constants();
    let compatibility_bindings = KeyBindings::from_constants();
    let event = seaglass_ui_model::shortcuts::KeyEvent::new("ArrowUp", false, false, false, false);

    assert_eq!(
        owner_bindings.get_table_action(&event),
        KeyboardAction::MoveUp
    );
    assert_eq!(
        owner_bindings.get_table_action(&event),
        compatibility_bindings.get_table_action(&event)
    );
}

#[test]
fn shortcuts_owner_module_rejects_unmapped_key() {
    let owner_bindings = seaglass_ui_model::shortcuts::KeyBindings::from_constants();
    let event = seaglass_ui_model::shortcuts::KeyEvent::new("Unmapped", false, false, false, false);

    assert_eq!(
        owner_bindings.get_table_action(&event),
        KeyboardAction::None
    );
}

#[test]
fn pipeline_ui_state_tracks_selected_node() {
    let mut state = PipelineUiState::empty();

    state.select_node(SELECTED_NODE_ID);

    assert_eq!(state.selected_node_id(), Some(SELECTED_NODE_ID));
    assert_eq!(state.require_selected_node_id(), Ok(SELECTED_NODE_ID));
}

#[test]
fn pipeline_ui_state_missing_selection_fails_closed() {
    let state = PipelineUiState::empty();

    let error = state
        .require_selected_node_id()
        .expect_err("empty UI state should not fabricate a selected node");

    assert_eq!(error.to_string(), "pipeline UI state has no selected node");
}

#[test]
fn action_item_execute_invokes_callback() {
    let was_called = Rc::new(Cell::new(false));
    let callback_flag = Rc::clone(&was_called);
    let action = ActionItem::new(
        "Export".to_string(),
        Rc::new(move || callback_flag.set(true)),
    );

    assert_eq!(action.label, "Export");
    action.execute();
    assert!(was_called.get());
}

fn flow_nodes() -> Vec<FlowNodeView<'static>> {
    vec![
        FlowNodeView::from_top_left("source", UiPoint::new(NODE_A_X, NODE_A_Y)),
        FlowNodeView::from_top_left("target", UiPoint::new(NODE_B_X, NODE_B_Y)),
    ]
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn flow_stable_hit_testing_detects_output_port() {
    let nodes = flow_nodes();
    let source_output = UiPoint::new(NODE_A_X + NODE_WIDTH, NODE_A_Y + NODE_CENTER_Y_OFFSET);

    let hit = seaglass_ui_model::flow::interactions::find_clicked_flow_port(source_output, &nodes);

    assert_eq!(
        hit,
        Some(PortRef::new(
            NodeOrdinal::new(SOURCE_ORDINAL),
            PortKind::Output,
        ))
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn flow_hit_testing_detects_output_port() {
    let nodes = flow_nodes();
    let source_output = UiPoint::new(NODE_A_X + NODE_WIDTH, NODE_A_Y + NODE_CENTER_Y_OFFSET);

    let hit = seaglass_ui_model::flow::interactions::find_clicked_port(source_output, &nodes);

    assert_eq!(hit, Some((GraphNodeIndex::new(0), true)));
}

#[test]
fn flow_hit_testing_rejects_empty_space() {
    let nodes = flow_nodes();
    let outside = UiPoint::new(OUTSIDE_X, OUTSIDE_Y);

    assert_eq!(
        seaglass_ui_model::flow::interactions::find_clicked_node(outside, &nodes),
        None
    );
    assert_eq!(
        seaglass_ui_model::flow::interactions::find_clicked_port(outside, &nodes),
        None
    );
}

#[test]
fn flow_stable_port_connection_completes_output_to_input() {
    let nodes = flow_nodes();
    let connecting_from = Some(PortRef::new(
        NodeOrdinal::new(SOURCE_ORDINAL),
        PortKind::Output,
    ));
    let clicked_port = PortRef::new(NodeOrdinal::new(TARGET_ORDINAL), PortKind::Input);

    let (new_connecting, connection) =
        seaglass_ui_model::flow::interactions::handle_flow_port_connection(
            clicked_port,
            connecting_from,
            &nodes,
        );

    assert_eq!(new_connecting, None);
    assert_eq!(
        connection,
        Some(("source".to_string(), "target".to_string()))
    );
}

#[test]
fn flow_stable_port_connection_rejects_invalid_clicked_node() {
    let nodes = flow_nodes();
    let connecting_from = Some(PortRef::new(
        NodeOrdinal::new(SOURCE_ORDINAL),
        PortKind::Output,
    ));
    let clicked_port = PortRef::new(NodeOrdinal::new(INVALID_NODE_ORDINAL), PortKind::Input);

    let (new_connecting, connection) =
        seaglass_ui_model::flow::interactions::handle_flow_port_connection(
            clicked_port,
            connecting_from,
            &nodes,
        );

    assert_eq!(new_connecting, connecting_from);
    assert_eq!(connection, None);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn flow_stable_nearest_port_rejects_invalid_pending_node() {
    let nodes = flow_nodes();
    let connecting_from = Some(PortRef::new(
        NodeOrdinal::new(INVALID_NODE_ORDINAL),
        PortKind::Output,
    ));
    let source_output = UiPoint::new(NODE_A_X + NODE_WIDTH, NODE_A_Y + NODE_CENTER_Y_OFFSET);

    let nearest = seaglass_ui_model::flow::interactions::find_nearest_connectable_port(
        source_output,
        connecting_from,
        &nodes,
    );

    assert_eq!(nearest, None);
}

#[test]
fn flow_port_connection_completes_output_to_input() {
    let nodes = flow_nodes();
    let connecting_from = Some((GraphNodeIndex::new(0), true));

    let (new_connecting, connection) =
        seaglass_ui_model::flow::interactions::handle_port_connection(
            GraphNodeIndex::new(1),
            false,
            connecting_from,
            &nodes,
        );

    assert_eq!(new_connecting, None);
    assert_eq!(
        connection,
        Some(("source".to_string(), "target".to_string()))
    );
}

#[test]
fn flow_port_connection_rejects_same_direction() {
    let nodes = flow_nodes();
    let connecting_from = Some((GraphNodeIndex::new(0), true));

    let (new_connecting, connection) =
        seaglass_ui_model::flow::interactions::handle_port_connection(
            GraphNodeIndex::new(1),
            true,
            connecting_from,
            &nodes,
        );

    assert_eq!(new_connecting, connecting_from);
    assert_eq!(connection, None);
}

#[test]
fn flow_layout_assigns_grid_positions() {
    let mut nodes = vec![LayoutNode::new(None), LayoutNode::new(None)];

    seaglass_ui_model::flow::node_layout::arrange_nodes_in_grid(&mut nodes);

    assert_eq!(nodes[0].position, Some(UiPoint::new(NODE_A_X, NODE_A_Y)));
    assert_eq!(
        nodes[1].position,
        Some(UiPoint::new(GRID_SECOND_NODE_X, DEFAULT_LAYOUT_Y))
    );
}

#[test]
fn flow_layout_finds_alternative_when_start_is_occupied() {
    let nodes = vec![LayoutNode::new(Some(UiPoint::new(NODE_A_X, NODE_A_Y)))];

    let free_position = seaglass_ui_model::flow::node_layout::find_free_position(&nodes);

    assert_ne!(free_position, UiPoint::new(NODE_A_X, NODE_A_Y).into());
}

fn transformed_visual_graph_state() -> VisualGraphState {
    VisualGraphState {
        currently_dragging: None,
        connecting_from: None,
        connecting_from_role: None,
        connecting_from_unmatched: false,
        mouse_position: UiPoint::new(DEFAULT_COORDINATE, DEFAULT_COORDINATE),
        snapped_position: None,
        zoom: ZOOM,
        pan_x: PAN_X,
        pan_y: PAN_Y,
        is_panning: false,
        last_pan_position: UiPoint::new(DEFAULT_COORDINATE, DEFAULT_COORDINATE),
        context_menu: None,
        pending_menu_action: None,
        keyboard_connect_candidate: None,
        canvas_offset_x: DEFAULT_COORDINATE,
        canvas_offset_y: DEFAULT_COORDINATE,
        canvas_width: DEFAULT_CANVAS_WIDTH,
        canvas_height: DEFAULT_CANVAS_HEIGHT,
    }
}

#[test]
fn flow_coordinate_transform_round_trips() {
    let state = transformed_visual_graph_state();
    let original = UiPoint::new(NODE_B_X, NODE_B_Y);

    let screen = seaglass_ui_model::flow::state::world_to_screen(original, &state);
    let world = seaglass_ui_model::flow::state::screen_to_world(screen, &state);

    assert_eq!(world, original);
}
