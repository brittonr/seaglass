//! Main transformation component with modular architecture
//!
//! This component provides the main UI for editing transformations with a focus on
//! clean separation of concerns and reusable modular components.

use super::helpers::*;
use dioxus::prelude::*;

/// Component data fetched in a single read
struct Loaded {
    transformation_data: Data,
    available_columns: Vec<String>,
    transformation_count: usize,
}

/// Main transformation component - now under 50 lines!
#[component]
pub fn TransformationComp(
    node_n: usize,
    transformation_n: usize,
    mut node_radio: dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    mut command_history_radio: dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) -> Element {
    let component_data = match read_data(LoadRequest {
        n: node_n,
        t: transformation_n,
        radio: &node_radio,
    }) {
        Some(d) => d,
        None => return rsx! { div { "Node or transformation not found" } },
    };

    // Extract details and initialize state
    let details =
        extract_transformation_details(&component_data.transformation_data.transformation);
    let state = initialize_state(&component_data.transformation_data.transformation);
    let available_columns = use_signal(|| component_data.available_columns.clone());

    let command_context = CommandContext {
        data: component_data.transformation_data.clone(),
        n: transformation_n,
        node_radio,
        command_history_radio,
    };

    // Create event handlers
    let handlers =
        create_event_handlers(command_context.clone(), component_data.transformation_count);

    let update_column = make_column_handler(state.clone(), command_context.clone());
    let toggle_output_mode = make_output_toggle_handler(state.clone(), command_context.clone());
    let on_output_column_change =
        make_output_column_handler(state.clone(), command_context.clone());

    rsx! {
        TransformationCard {
            transformation_n,
            node_n,
            details,
            state,
            available_columns: available_columns(),
            handlers,
            update_column,
            toggle_output_mode,
            on_output_column_change,
            transformation: component_data.transformation_data.transformation.clone(),
            node_radio,
            command_history_radio,
        }
    }
}

/// Inner card rendering — keeps TransformationComp focused on data/handler setup.
#[component]
fn TransformationCard(
    transformation_n: usize,
    node_n: usize,
    details: TransformationDetails,
    state: State,
    available_columns: Vec<String>,
    handlers: Handlers,
    update_column: EventHandler<String>,
    toggle_output_mode: EventHandler<Event<MouseData>>,
    on_output_column_change: EventHandler<String>,
    transformation: seaglass_types::pipeline::Transformation,
    node_radio: dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    command_history_radio: dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) -> Element {
    let item_testid = format!("transform-item-{transformation_n}");
    rsx! {
        li {
            "data-testid": "{item_testid}",
            seaglass_ui::components::Card {
                class: "card-compact",
                has_shadow: false,

                {super::ui::header::render(super::ui::HeaderArgs {
                    type_name: &details.type_name,
                    initial_column: &details.initial_column,
                    is_enabled: details.is_enabled,
                })}

                div {
                    class: "transformation-content",
                    if should_show_column_editor(&details.type_name) {
                        {super::ui::column::render(super::ui::ColumnArgs {
                            type_name: details.type_name.clone(),
                            column_signal: state.column_signal,
                            validation_error: state.validation_error,
                            available_columns: available_columns.clone(),
                            update_column,
                        })}
                        {super::ui::output::render(super::ui::OutputArgs {
                            output_mode_signal: state.output_mode_signal,
                            output_column_signal: state.output_column_signal,
                            output_validation_error: state.output_validation_error,
                            toggle_output_mode,
                            on_output_column_change,
                        })}
                    }
                    {super::ui::parameters::render(super::ui::ParameterArgs {
                        type_name: details.type_name.clone(),
                        node_n,
                        transformation_n,
                        where_clause: details.where_clause.clone(),
                        transformation_params: details.transformation_params.clone(),
                        available_columns: available_columns.clone(),
                        node_radio,
                        command_history_radio,
                    })}
                }

                {super::ui::actions::render(super::ui::ActionArgs {
                    is_enabled: details.is_enabled,
                    toggle_handler: handlers.toggle,
                    move_up_handler: handlers.move_up,
                    move_down_handler: handlers.move_down,
                    duplicate_handler: handlers.duplicate,
                    remove_handler: handlers.remove,
                })}
            }
        }
    }
}

// =============================================================================
// Data fetching
// =============================================================================

struct LoadRequest<'a> {
    n: usize,
    t: usize,
    radio: &'a dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
}

fn read_data(request: LoadRequest<'_>) -> Option<Loaded> {
    let state = request.radio.read();
    debug_assert!(state.pipeline.len() <= state.pipeline.capacity());
    debug_assert!(state.pipeline.iter().all(|node| !node.id.is_empty()));
    let node = state.pipeline.get(request.n)?;
    let transformation = node.transformations.get(request.t)?.clone();
    Some(Loaded {
        transformation_data: Data {
            transformation,
            node_id: node.id.clone(),
        },
        available_columns: get_columns_from_dataframe(
            crate::services::node_data_service::get_input_dataframe(request.n, &state).as_ref(),
        ),
        transformation_count: node.transformations.len(),
    })
}

// =============================================================================
// Extracted event handler builders
// =============================================================================

fn make_column_handler(state: State, command_context: CommandContext) -> EventHandler<String> {
    EventHandler::new(move |value: String| {
        handle_column_update(
            value,
            command_context.clone(),
            ColumnUpdateSignals {
                column_signal: state.column_signal,
                validation_error: state.validation_error,
            },
        );
    })
}

fn make_output_toggle_handler(
    mut state: State,
    command_context: CommandContext,
) -> EventHandler<Event<MouseData>> {
    EventHandler::new(move |_: Event<MouseData>| {
        let (new_mode, new_col) = handle_output_mode_toggle(
            OutputModeToggleRequest {
                current_mode: &state.output_mode_signal.read(),
                column_name: state.column_signal.read().as_deref().unwrap_or(""),
                current_output_column: &state.output_column_signal.read(),
            },
            command_context.clone(),
        );
        state.output_mode_signal.set(new_mode);
        state.output_column_signal.set(new_col);
    })
}

fn make_output_column_handler(
    mut state: State,
    command_context: CommandContext,
) -> EventHandler<String> {
    EventHandler::new(move |value: String| {
        state.output_validation_error.set(String::new());
        state.output_column_signal.set(value.clone());

        let transformation_n = match u64::try_from(command_context.n) {
            Ok(index) => index,
            Err(_) => {
                tracing::error!(
                    "Failed to update output column: transformation index {} does not fit in u64",
                    command_context.n
                );
                return;
            }
        };

        let mut transformation = command_context.data.transformation.clone();
        let current_mode = state.output_mode_signal.read();
        let output_mode = compute_output_mode_for_column_change(OutputColumnChange {
            current_mode: current_mode.as_str(),
            value: &value,
        });
        if matches!(output_mode, seaglass_types::pipeline::OutputMode::Replace) {
            transformation.column = value;
        }
        transformation.output_mode = output_mode;

        let mut radio = command_context.node_radio;
        let mut hist = command_context.command_history_radio;
        let command = Box::new(crate::commands::UpdateTransformationCommand::new_at(
            command_context.data.node_id.clone(),
            transformation_n,
            transformation,
            crate::time::merge_instant(),
            crate::time::command_timestamp(),
        ));
        if let Err(error) = crate::commands::execute_command(command, &mut radio, &mut hist) {
            tracing::error!("Failed to update output column: {error}");
        }
    })
}
