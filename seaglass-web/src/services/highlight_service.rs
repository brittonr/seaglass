//! Imperative shell: Highlighting and navigation helpers for radio state management.
//!
//! This service provides shared helper functions for highlighting rows and navigating
//! to nodes, avoiding duplication across components.

use crate::models::DataChannel;
use dioxus_radio::prelude::Radio;
use seaglass_types::pipeline::Pipeline;
use seaglass_viewmodel::display::table_logic::compute_highlighted_rows;

/// Set highlighted rows on pipeline state from validation error data.
/// Uses the functional core `compute_highlighted_rows` to build the data, then writes to state.
pub(crate) fn set_highlighted_rows(
    radio: &mut Radio<Pipeline, DataChannel>,
    rows: &[usize],
    color: &Option<String>,
) {
    let highlighted_rows: Vec<u64> = rows
        .iter()
        .filter_map(|row| u64::try_from(*row).ok())
        .collect();
    let highlighted = compute_highlighted_rows(&highlighted_rows, color);
    let highlighted: Vec<(usize, Option<String>)> = highlighted
        .into_iter()
        .filter_map(|(row, color)| Some((usize::try_from(row).ok()?, color)))
        .collect();
    let mut state = radio.write();
    state.highlighted_rows = highlighted;
    drop(state);
}
