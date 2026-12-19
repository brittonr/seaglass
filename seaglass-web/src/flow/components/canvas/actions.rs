//! Shell helpers for canvas context-menu actions.

struct NewNodeWorldPosition {
    x: f32,
    y: f32,
}

pub(super) fn execute_pending_menu_action(
    action: seaglass_ui_model::flow::state::PendingMenuAction,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    command_history_radio: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) {
    match action {
        seaglass_ui_model::flow::state::PendingMenuAction::AddNode { world_x, world_y } => {
            execute_add_node(
                NewNodeWorldPosition {
                    x: world_x,
                    y: world_y,
                },
                global_radio,
                command_history_radio,
            );
        }
        seaglass_ui_model::flow::state::PendingMenuAction::DeleteNode { ref node_id } => {
            execute_delete_node(node_id, global_radio, command_history_radio);
        }
        seaglass_ui_model::flow::state::PendingMenuAction::Disconnect { ref node_id } => {
            execute_disconnect(node_id, global_radio, command_history_radio);
        }
    }
}

fn execute_add_node(
    position: NewNodeWorldPosition,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    command_history_radio: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) {
    debug_assert!(position.x.is_finite());
    debug_assert!(position.y.is_finite());

    let node_id = crate::ids::node_id();
    let Ok(node_id) = seaglass_kernel::pipeline::NodeId::try_from(node_id) else {
        tracing::error!("Generated node ID is empty");
        return;
    };
    let node = seaglass_viewmodel::display::state_construction::build_new_node(
        seaglass_viewmodel::display::state_construction::NewNodeInput {
            node_id,
            file_loaded: false,
            position: seaglass_viewmodel::display::state_construction::NewNodePosition {
                x: position.x,
                y: position.y,
            },
        },
    );
    let command = Box::new(crate::commands::AddNodeCommand::new_at(
        node,
        crate::time::command_timestamp(),
    ));
    if let Err(error) =
        crate::commands::execute_command(command, global_radio, command_history_radio)
    {
        tracing::error!("Failed to add node: {}", error);
    }
}

fn execute_delete_node(
    node_id: &str,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    command_history_radio: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) {
    debug_assert_ne!(node_id.len(), 0);

    let command = Box::new(crate::commands::DeleteNodeCommand::new_at(
        node_id,
        crate::time::command_timestamp(),
    ));
    if let Err(error) =
        crate::commands::execute_command(command, global_radio, command_history_radio)
    {
        tracing::error!("Failed to delete node: {}", error);
    }
}

fn execute_disconnect(
    node_id: &str,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    command_history_radio: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) {
    debug_assert_ne!(node_id.len(), 0);

    let command = Box::new(crate::commands::DeleteConnectionCommand::new_at(
        node_id,
        crate::time::command_timestamp(),
    ));
    if let Err(error) =
        crate::commands::execute_command(command, global_radio, command_history_radio)
    {
        tracing::error!("Failed to disconnect: {}", error);
    }
}
