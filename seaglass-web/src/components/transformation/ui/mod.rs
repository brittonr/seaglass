//! Transformation parameter UI render helpers.

pub(crate) mod actions;
pub(crate) mod column;
pub(crate) mod header;
pub(crate) mod model;
pub(crate) mod output;
pub(crate) mod parameters;

pub(crate) struct HeaderArgs<'a> {
    pub type_name: &'a str,
    pub initial_column: &'a Option<String>,
    pub is_enabled: bool,
}

pub(crate) struct ColumnArgs {
    pub type_name: String,
    pub column_signal: dioxus::prelude::Signal<Option<String>>,
    pub validation_error: dioxus::prelude::Signal<String>,
    pub available_columns: Vec<String>,
    pub update_column: dioxus::prelude::EventHandler<String>,
}

pub(crate) struct OutputArgs {
    pub output_mode_signal: dioxus::prelude::Signal<String>,
    pub output_column_signal: dioxus::prelude::Signal<String>,
    pub output_validation_error: dioxus::prelude::Signal<String>,
    pub toggle_output_mode: dioxus::prelude::EventHandler<dioxus::prelude::MouseEvent>,
    pub on_output_column_change: dioxus::prelude::EventHandler<String>,
}

pub(crate) struct ParameterArgs {
    pub type_name: String,
    pub node_n: usize,
    pub transformation_n: usize,
    pub where_clause: Option<String>,
    pub transformation_params: Option<std::collections::HashMap<String, String>>,
    pub available_columns: Vec<String>,
    pub node_radio: dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    pub command_history_radio:
        dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
}

pub(crate) struct ActionArgs {
    pub is_enabled: bool,
    pub toggle_handler: dioxus::prelude::EventHandler<dioxus::prelude::MouseEvent>,
    pub move_up_handler: dioxus::prelude::EventHandler<dioxus::prelude::MouseEvent>,
    pub move_down_handler: dioxus::prelude::EventHandler<dioxus::prelude::MouseEvent>,
    pub duplicate_handler: dioxus::prelude::EventHandler<dioxus::prelude::MouseEvent>,
    pub remove_handler: dioxus::prelude::EventHandler<dioxus::prelude::MouseEvent>,
}
