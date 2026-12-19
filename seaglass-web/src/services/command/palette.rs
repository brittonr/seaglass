//! Command palette action execution shell.

mod groups;

pub(super) type Action = seaglass_viewmodel::command_registry::PaletteAction;
pub(super) type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
pub(super) type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;

const DUPLICATE_NODE_OFFSET_PX: f32 = 40.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ActionRoute {
    AddNode,
    DeleteNode,
    DuplicateNode,
    AddTransformation,
    Unknown,
    Ignored,
}

fn action_route(action: &Action) -> ActionRoute {
    match action {
        Action::AddNode => ActionRoute::AddNode,
        Action::DeleteSelectedNode => ActionRoute::DeleteNode,
        Action::DuplicateSelectedNode => ActionRoute::DuplicateNode,
        Action::AddTransformation { .. } => ActionRoute::AddTransformation,
        Action::Unknown(_) => ActionRoute::Unknown,
        _ => ActionRoute::Ignored,
    }
}

pub fn execute_action(
    command_id: &str,
    mut global_radio: PipelineRadio,
    mut command_history_radio: HistoryRadio,
    show_layout_customization: Option<dioxus::prelude::Signal<bool>>,
) {
    debug_assert_ne!(command_id.len(), 0);
    debug_assert_eq!(command_id.trim(), command_id);

    let is_flexible_enabled = crate::config::FEATURE_FLAGS.is_flexible_layout_enabled();
    let history_state = command_history_radio.read().state();
    let has_selected_node = global_radio.read().selected_node_id.is_some();
    let availability = seaglass_viewmodel::command_registry::palette_command_availability(
        command_id,
        seaglass_viewmodel::command_registry::PaletteCommandContext {
            can_undo: history_state.can_undo,
            can_redo: history_state.can_redo,
            has_selected_node,
            flexible_layout_enabled: is_flexible_enabled,
            layout_customization_available: show_layout_customization.is_some(),
        },
    );
    if let Some(reason) = availability.disabled_reason() {
        tracing::info!("Command palette command '{command_id}' is unavailable: {reason}");
        return;
    }

    let action = seaglass_viewmodel::command_registry::resolve_palette_command(
        command_id,
        is_flexible_enabled,
    );

    if groups::handle_edit_action(&action, &mut global_radio, &mut command_history_radio) {
        return;
    }
    if groups::handle_view_action(&action, show_layout_customization) {
        return;
    }
    if groups::handle_file_action(&action, &mut global_radio, &mut command_history_radio) {
        return;
    }
    if groups::handle_info_action(&action) {
        return;
    }

    match action_route(&action) {
        ActionRoute::AddNode => {
            if let Err(error) = crate::services::menu::action::Handler::handle_add_node(
                &mut command_history_radio,
                &mut global_radio,
            ) {
                tracing::error!("Command palette add node failed: {error}");
            }
        }
        ActionRoute::DeleteNode => {
            if let Err(error) = crate::services::menu::action::Handler::handle_remove_node(
                &mut command_history_radio,
                &mut global_radio,
                None,
            ) {
                tracing::error!("Command palette delete node failed: {error}");
            }
        }
        ActionRoute::DuplicateNode => {
            handle_duplicate_node(&mut global_radio, &mut command_history_radio);
        }
        ActionRoute::AddTransformation => {
            if let Action::AddTransformation { type_name } = action {
                handle_add_transformation(
                    &type_name,
                    &mut global_radio,
                    &mut command_history_radio,
                );
            }
        }
        ActionRoute::Unknown => {
            if let Action::Unknown(id) = action {
                tracing::warn!("Command palette: unknown command '{id}'");
            }
        }
        ActionRoute::Ignored => {}
    }
}

fn handle_duplicate_node(
    global_radio: &mut PipelineRadio,
    command_history_radio: &mut HistoryRadio,
) {
    let selected_id = global_radio.read().selected_node_id.clone();
    debug_assert!(selected_id.as_ref().is_none_or(|id| !id.is_empty()));
    debug_assert!(selected_id
        .as_ref()
        .is_none_or(|id| id.len() <= id.capacity()));
    let Some(selected_id) = selected_id else {
        tracing::info!("Duplicate node: no node selected");
        return;
    };

    let cloned = {
        let pipeline = global_radio.read();
        pipeline
            .pipeline
            .iter()
            .find(|node| node.id == selected_id)
            .map(|node| {
                let mut clone = node.clone();
                clone.id = crate::ids::duplicated_node_id(&node.id)
                    .try_into()
                    .expect("generated duplicate node ID is nonblank");
                clone.name = format!("{} (copy)", node.name);
                if let Some(ref mut position) = clone.position {
                    position.x += DUPLICATE_NODE_OFFSET_PX;
                    position.y += DUPLICATE_NODE_OFFSET_PX;
                }
                clone
            })
    };

    if let Some(node) = cloned {
        if let Err(error) = crate::commands::execute_command(
            Box::new(crate::commands::node_commands::AddNodeCommand::new_at(
                node,
                crate::time::command_timestamp(),
            )),
            global_radio,
            command_history_radio,
        ) {
            tracing::error!("Command palette duplicate node failed: {error}");
        }
    }
}

fn handle_add_transformation(
    type_name: &str,
    global_radio: &mut PipelineRadio,
    command_history_radio: &mut HistoryRadio,
) {
    debug_assert_ne!(type_name.len(), 0);
    debug_assert_eq!(type_name.trim(), type_name);

    let selected_id = global_radio.read().selected_node_id.clone();
    let Some(node_id) = selected_id else {
        tracing::info!("Add transformation: no node selected");
        return;
    };

    let transformation = seaglass_types::pipeline::Transformation::new(
        type_name,
        "",
        &format!("{type_name} transformation"),
    );

    if let Err(error) = crate::commands::execute_command(
        Box::new(
            crate::commands::transformation_commands::AddTransformationCommand::new_at(
                node_id,
                transformation,
                crate::time::command_timestamp(),
            ),
        ),
        global_radio,
        command_history_radio,
    ) {
        tracing::error!("Command palette add transformation failed: {error}");
    }
}
