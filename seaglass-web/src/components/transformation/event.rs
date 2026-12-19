//! Shared transformation component event actions.

type CommandResult = std::result::Result<(), crate::commands::CommandError>;
type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;
type Direction = seaglass_viewmodel::display::transformation_helpers::ReorderDirection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OrderRequest {
    direction: Direction,
    index: usize,
    count: usize,
}

pub(crate) struct MoveArgs<'a> {
    pub node_id: String,
    pub n: usize,
    pub cap: usize,
    pub node_radio: &'a PipelineRadio,
    pub command_history_radio: &'a HistoryRadio,
}

fn command_index(n: usize) -> Result<u64, crate::commands::CommandError> {
    u64::try_from(n).map_err(|_| {
        crate::commands::CommandError::InvalidState(format!(
            "transformation index {n} does not fit in u64"
        ))
    })
}

fn reorder(request: OrderRequest) -> Result<Option<Vec<u64>>, crate::commands::CommandError> {
    seaglass_viewmodel::display::transformation_helpers::compute_reorder(
        seaglass_viewmodel::display::transformation_helpers::ReorderRequest {
            direction: request.direction,
            index: command_index(request.index)?,
            count: command_index(request.count)?,
        },
    )
    .map(Some)
    .map_or(Ok(None), Ok)
}

/// Toggle transformation on/off using command system.
pub(crate) fn toggle(
    node_id: String,
    n: usize,
    node_radio: &PipelineRadio,
    command_history_radio: &HistoryRadio,
) -> CommandResult {
    let mut pipeline_radio = *node_radio;
    let mut cmd_history_radio = *command_history_radio;

    let command = Box::new(crate::commands::ToggleTransformationCommand::new_at(
        node_id,
        command_index(n)?,
        crate::time::command_timestamp(),
    ));
    crate::commands::execute_command(command, &mut pipeline_radio, &mut cmd_history_radio)
}

/// Move transformation up using command system.
pub(crate) fn move_up(args: MoveArgs<'_>) -> CommandResult {
    move_order(args, Direction::Up)
}

/// Move transformation down using command system.
pub(crate) fn move_down(args: MoveArgs<'_>) -> CommandResult {
    move_order(args, Direction::Down)
}

fn move_order(args: MoveArgs<'_>, direction: Direction) -> CommandResult {
    debug_assert!(args.n <= args.cap);
    debug_assert_ne!(args.node_id.len(), 0);

    let mut pipeline_radio = *args.node_radio;
    let mut cmd_history_radio = *args.command_history_radio;

    if let Some(new_order) = reorder(OrderRequest {
        direction,
        index: args.n,
        count: args.cap,
    })? {
        let command = Box::new(crate::commands::ReorderTransformationsCommand::new_at(
            args.node_id,
            new_order,
            crate::time::command_timestamp(),
        ));
        crate::commands::execute_command(command, &mut pipeline_radio, &mut cmd_history_radio)
    } else {
        Ok(())
    }
}

/// Remove transformation using command system.
pub(crate) fn remove(
    node_id: String,
    n: usize,
    node_radio: &PipelineRadio,
    command_history_radio: &HistoryRadio,
) -> CommandResult {
    let mut pipeline_radio = *node_radio;
    let mut cmd_history_radio = *command_history_radio;

    let command = Box::new(crate::commands::DeleteTransformationCommand::new_at(
        node_id,
        command_index(n)?,
        crate::time::command_timestamp(),
    ));
    crate::commands::execute_command(command, &mut pipeline_radio, &mut cmd_history_radio)
}

/// Duplicate transformation using command system.
pub(crate) fn duplicate(
    node_id: String,
    transformation: seaglass_types::pipeline::Transformation,
    node_radio: &PipelineRadio,
    command_history_radio: &HistoryRadio,
) -> CommandResult {
    let mut pipeline_radio = *node_radio;
    let mut cmd_history_radio = *command_history_radio;

    let command = Box::new(crate::commands::AddTransformationCommand::new_at(
        node_id,
        transformation,
        crate::time::command_timestamp(),
    ));
    crate::commands::execute_command(command, &mut pipeline_radio, &mut cmd_history_radio)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_INDEX: usize = 0;
    const SECOND_INDEX: usize = 1;
    const ITEM_COUNT: usize = 2;

    #[test]
    fn command_index_accepts_valid_values() {
        assert_eq!(command_index(SECOND_INDEX).unwrap(), SECOND_INDEX as u64);
    }

    #[test]
    fn reorder_returns_new_order_for_valid_move() {
        assert_eq!(
            reorder(OrderRequest {
                direction: Direction::Down,
                index: FIRST_INDEX,
                count: ITEM_COUNT,
            })
            .unwrap(),
            Some(vec![SECOND_INDEX as u64, FIRST_INDEX as u64])
        );
    }

    #[test]
    fn reorder_returns_none_for_invalid_boundary_move() {
        assert_eq!(
            reorder(OrderRequest {
                direction: Direction::Up,
                index: FIRST_INDEX,
                count: ITEM_COUNT,
            })
            .unwrap(),
            None
        );
    }
}
