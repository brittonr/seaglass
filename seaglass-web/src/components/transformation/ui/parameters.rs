//! Parameter-specific editor rendering.

use dioxus::prelude::*;

pub(crate) fn render(args: super::ParameterArgs) -> Element {
    debug_assert!(!args.type_name.is_empty());
    debug_assert!(args.available_columns.len() <= args.available_columns.capacity());

    match super::model::editor_kind(&args.type_name) {
        super::model::EditorKind::Filter => render_filter_editor(args),
        super::model::EditorKind::Conditional => render_conditional_editor(args),
        super::model::EditorKind::Export => render_export_editor(args),
        super::model::EditorKind::Dynamic => render_dynamic_editor(args),
    }
}

fn render_filter_editor(args: super::ParameterArgs) -> Element {
    debug_assert!(!args.type_name.is_empty());
    debug_assert!(args.available_columns.len() <= args.available_columns.capacity());

    rsx! {
        crate::components::transformation::parameter_editors::FilterWhereEditor {
            node_n: args.node_n,
            transformation_n: args.transformation_n,
            initial_where_clause: args.where_clause.unwrap_or_default(),
            available_columns: args.available_columns,
            node_radio: args.node_radio,
            command_history_radio: args.command_history_radio,
        }
    }
}

fn render_conditional_editor(args: super::ParameterArgs) -> Element {
    debug_assert!(!args.type_name.is_empty());
    debug_assert!(args.available_columns.len() <= args.available_columns.capacity());

    let node_n = args.node_n;
    let transformation_n = args.transformation_n;
    let node_radio = args.node_radio;
    let command_history_radio = args.command_history_radio;

    rsx! {
        crate::components::transformation_builder::SqlWhereEditor {
            value: args.where_clause.unwrap_or_default(),
            available_columns: args.available_columns,
            on_change: EventHandler::new(move |new_value: String| {
                if let Err(error) = crate::components::transformation::validation::validate_where_clause_and_save(
                    crate::components::transformation::validation::WhereClauseSaveArgs {
                        where_clause: new_value,
                        node: node_n,
                        transformation: transformation_n,
                        node_radio: &node_radio,
                        command_history_radio: &command_history_radio,
                    },
                ) {
                    tracing::warn!("Failed to save WHERE clause: {error}");
                }
            }),
            sample_data: None,
        }
    }
}

fn render_export_editor(args: super::ParameterArgs) -> Element {
    debug_assert!(!args.type_name.is_empty());
    debug_assert!(args.node_n <= args.node_n.saturating_add(1));

    rsx! {
        crate::components::transformation::parameter_editors::ExportConfigEditor {
            n: args.node_n,
            t: args.transformation_n,
            transformation_params: args.transformation_params,
            node_radio: args.node_radio,
            command_history_radio: args.command_history_radio,
        }
    }
}

fn render_dynamic_editor(args: super::ParameterArgs) -> Element {
    debug_assert!(!args.type_name.is_empty());
    debug_assert!(args.available_columns.len() <= args.available_columns.capacity());

    let node_n = args.node_n;
    let transformation_n = args.transformation_n;
    let node_radio = args.node_radio;
    let command_history_radio = args.command_history_radio;

    rsx! {
        crate::components::dynamic_transformation_form::DynamicTransformationForm {
            transformation_type: args.type_name,
            available_columns: args.available_columns,
            on_params_change: EventHandler::new(move |new_params: std::collections::HashMap<String, String>| {
                if let Err(error) = crate::components::transformation::validation::save_params(
                    crate::components::transformation::validation::ParameterSaveArgs {
                        new_params,
                        node: node_n,
                        transformation: transformation_n,
                        node_radio: &node_radio,
                        command_history_radio: &command_history_radio,
                    },
                ) {
                    tracing::warn!("Failed to update transformation parameters: {error}");
                }
            }),
            current_params: args.transformation_params.unwrap_or_default(),
        }
    }
}
