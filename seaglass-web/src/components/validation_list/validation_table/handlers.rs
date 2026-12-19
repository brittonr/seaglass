//! Command-dispatch handlers for validation table actions.

use dioxus::prelude::{EventHandler, Signal, WritableExt};
use dioxus_radio::prelude::Radio;
use seaglass_validation_viewmodel::validation_display::{
    compute_move_down_order, compute_move_up_order,
};

#[derive(Clone, PartialEq)]
pub(super) struct ActionSet {
    pub toggle: EventHandler<usize>,
    pub move_up: EventHandler<usize>,
    pub move_down: EventHandler<usize>,
    pub edit: EventHandler<usize>,
    pub delete: EventHandler<usize>,
}

pub(super) struct CreateArgs {
    pub node_id: String,
    pub rules_len: usize,
    pub pipeline_radio: Radio<super::model::PipelineData, super::model::Channel>,
    pub history_radio: Radio<super::model::History, super::model::Channel>,
    pub editing_index: Signal<Option<usize>>,
}

struct ReorderArgs {
    node_id: String,
    rules_len: usize,
    pipeline_radio: Radio<super::model::PipelineData, super::model::Channel>,
    history_radio: Radio<super::model::History, super::model::Channel>,
    compute_new_order: fn(u64, u64) -> Option<Vec<u64>>,
    direction_label: &'static str,
}

pub(super) fn create(args: CreateArgs) -> ActionSet {
    debug_assert_ne!(args.node_id.len(), 0);
    ActionSet {
        toggle: make_toggle(
            args.node_id.clone(),
            args.pipeline_radio,
            args.history_radio,
        ),
        move_up: make_reorder(ReorderArgs {
            node_id: args.node_id.clone(),
            rules_len: args.rules_len,
            pipeline_radio: args.pipeline_radio,
            history_radio: args.history_radio,
            compute_new_order: compute_move_up_order,
            direction_label: "up",
        }),
        move_down: make_reorder(ReorderArgs {
            node_id: args.node_id.clone(),
            rules_len: args.rules_len,
            pipeline_radio: args.pipeline_radio,
            history_radio: args.history_radio,
            compute_new_order: compute_move_down_order,
            direction_label: "down",
        }),
        edit: make_edit(args.editing_index),
        delete: make_delete(args.node_id, args.pipeline_radio, args.history_radio),
    }
}

fn make_toggle(
    node_id: String,
    pipeline_radio: Radio<super::model::PipelineData, super::model::Channel>,
    history_radio: Radio<super::model::History, super::model::Channel>,
) -> EventHandler<usize> {
    EventHandler::new(move |index: usize| {
        let Some(rule_index) = super::model::index_to_u64(index) else {
            tracing::error!("Failed to toggle validation: index {index} exceeds u64 range");
            return;
        };
        let mut pipeline = pipeline_radio;
        let mut history = history_radio;
        let command = crate::commands::ToggleValidationCommand::new_at(
            node_id.clone(),
            rule_index,
            crate::time::command_timestamp(),
        );
        if let Err(error) =
            crate::commands::execute_command(Box::new(command), &mut pipeline, &mut history)
        {
            tracing::error!("Failed to toggle validation: {error}");
        }
    })
}

fn make_reorder(args: ReorderArgs) -> EventHandler<usize> {
    let ReorderArgs {
        node_id,
        rules_len,
        pipeline_radio,
        history_radio,
        compute_new_order,
        direction_label,
    } = args;
    debug_assert_ne!(node_id.len(), 0);
    debug_assert!(matches!(direction_label, "up" | "down"));

    EventHandler::new(move |index: usize| {
        debug_assert!(index < rules_len);
        let Some((rules_len_u64, rule_index)) =
            super::model::order_indices(super::model::OrderInput {
                count: rules_len,
                index,
            })
        else {
            tracing::error!(
                "Failed to move validation {direction_label}: index conversion overflow"
            );
            return;
        };
        if let Some(new_order) = compute_new_order(rules_len_u64, rule_index) {
            let mut pipeline = pipeline_radio;
            let mut history = history_radio;
            let command = crate::commands::ReorderValidationsCommand::new_at(
                node_id.clone(),
                new_order,
                crate::time::command_timestamp(),
            );
            if let Err(error) =
                crate::commands::execute_command(Box::new(command), &mut pipeline, &mut history)
            {
                tracing::error!("Failed to move validation {direction_label}: {error}");
            }
        }
    })
}

fn make_edit(mut editing_index: Signal<Option<usize>>) -> EventHandler<usize> {
    EventHandler::new(move |index: usize| {
        editing_index.set(Some(index));
    })
}

fn make_delete(
    node_id: String,
    pipeline_radio: Radio<super::model::PipelineData, super::model::Channel>,
    history_radio: Radio<super::model::History, super::model::Channel>,
) -> EventHandler<usize> {
    EventHandler::new(move |index: usize| {
        let Some(rule_index) = super::model::index_to_u64(index) else {
            tracing::error!("Failed to delete validation: index {index} exceeds u64 range");
            return;
        };
        let mut pipeline = pipeline_radio;
        let mut history = history_radio;
        let command = crate::commands::DeleteValidationCommand::new_at(
            node_id.clone(),
            rule_index,
            crate::time::command_timestamp(),
        );
        if let Err(error) =
            crate::commands::execute_command(Box::new(command), &mut pipeline, &mut history)
        {
            tracing::error!("Failed to delete validation: {error}");
        }
    })
}
