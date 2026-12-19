//! Section and container components for data tables

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_viewmodel::display::domain_types::{FrameHandle, Pipeline, ValidationReport};

use crate::commands::CommandHistory;
use crate::components::virtual_table::VirtualDataTable;
use crate::models::DataChannel;

use super::TableSelectionSignals;
use super::empty_states::NoDataAvailable;
use super::profile_row::ProfileStatsRow;
use super::table::DataTable;

const VIRTUAL_TABLE_THRESHOLD: usize = 50;

/// Component shown when a node is selected and has data
#[component]
pub fn NodeDataView(
    node_id: String,
    output_df: Option<FrameHandle>,
    input_df: Option<FrameHandle>,
    vr: Option<ValidationReport>,
    selection: TableSelectionSignals,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> Element {
    let df_to_display = output_df.or(input_df);

    match df_to_display {
        Some(df) => rsx! {
            DisplayDataFrame {
                df: df,
                node_id: node_id,
                vr: vr,
                selection,
                global_radio,
                command_history_radio,
            }
        },
        None => rsx! { NoDataAvailable {} },
    }
}

/// Component to display a valid DataFrame
#[component]
pub fn DisplayDataFrame(
    df: FrameHandle,
    node_id: String,
    vr: Option<ValidationReport>,
    selection: TableSelectionSignals,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> Element {
    if df.shared().height() == 0 || df.shared().width() == 0 {
        return rsx! { NoDataAvailable {} };
    }

    let height = df.shared().height();
    let width = df.shared().width();

    // Generate subtitle directly without memoization to ensure it updates
    let row_text = match height {
        1 => "1 row".to_string(),
        h => format!("{h} rows"),
    };
    let col_text = match width {
        1 => "1 col".to_string(),
        w => format!("{w} cols"),
    };
    let subtitle = format!("{row_text} × {col_text}");

    rsx! {
        DataFrameSection {
            title: "OUTPUT",
            subtitle: subtitle,
            row_text,
            col_text,
            df: df,
            node_id,
            vr,
            selection,
            global_radio,
            command_history_radio,
        }
    }
}

/// Component for displaying a DataFrame with header
#[component]
pub fn DataFrameSection(
    title: String,
    subtitle: String,
    row_text: String,
    col_text: String,
    df: FrameHandle,
    node_id: String,
    vr: Option<ValidationReport>,
    selection: TableSelectionSignals,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> Element {
    let show_profile = use_signal(|| false);
    let df_for_profile = df.clone();
    let profile_data = use_memo(move || {
        if *show_profile.read() {
            match seaglass_dataframe_display_adapter::column_profiles_from_dataframe(
                df_for_profile.shared(),
            ) {
                Ok(profiles) => profiles,
                Err(error) => {
                    tracing::warn!("column profile adapter failed: {error}");
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        }
    });

    rsx! {
        div {
            class: "dataframe-section",
                DataHeader {
                    title,
                    subtitle,
                    row_text,
                    col_text,
                    show_profile,
                }

            if *show_profile.read() {
                ProfileStatsRow { profiles: profile_data.read().clone() }
            }

            // Use virtual scrolling for datasets with more rows than fit in a typical viewport
            // Virtual scrolling provides better performance and memory efficiency
            if df.shared().height() > VIRTUAL_TABLE_THRESHOLD {
                VirtualDataTable {
                    df,
                    id: node_id,
                    rpt: vr,
                    selected_row: selection.selected_row,
                    selected_col: selection.selected_col,
                    hovered_col: selection.hovered_col,
                    global_radio,
                    command_history_radio,
                }
            } else {
                DataTable {
                    df,
                    node_id,
                    summary: vr,
                    selection,
                    global_radio,
                    command_history_radio,
                }
            }
        }
    }
}

/// Component for data header - compact debug info bar
#[component]
pub fn DataHeader(
    title: String,
    subtitle: String,
    row_text: String,
    col_text: String,
    mut show_profile: Signal<bool>,
) -> Element {
    let is_profile_active = *show_profile.read();
    let toggle_class = if is_profile_active {
        "profile-toggle active"
    } else {
        "profile-toggle"
    };

    rsx! {
        div {
            class: "data-header",
            div {
                class: "data-header-left",
                div {
                    class: "data-header-item",
                    span { class: "data-header-label", "NODE:" }
                    span { class: "data-header-value", "{title}" }
                }
            }
            div {
                class: "data-header-right",
                button {
                    class: "{toggle_class}",
                    "data-testid": "profile-toggle",
                    title: "Toggle column profiling",
                    onclick: move |_| { show_profile.set(!is_profile_active); },
                    "Profile"
                }
                div {
                    class: "data-header-item",
                    span {
                        class: "data-header-value",
                        "data-testid": "row-count-display",
                        "{row_text}"
                    }
                    span { class: "data-header-sep", "×" }
                    span {
                        class: "data-header-value",
                        "data-testid": "col-count-display",
                        "{col_text}"
                    }
                }
            }
        }
    }
}
