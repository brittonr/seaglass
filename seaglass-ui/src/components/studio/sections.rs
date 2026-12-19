//! Dioxus sections for live preview grid, clickable cell-pinned diagnostics, and provenance trace.

use dioxus::prelude::*;

use crate::components::badges::{Badge, BadgeSize, BadgeVariant};
use crate::components::buttons::{Button, ButtonSize, ButtonVariant};
use crate::components::cards::{Card, CardPadding, CardVariant};
use crate::components::tables::{DataTable, TableColumn, TableRow, TableVariant};

use super::model::{
    StudioCellDiagnosticDto, StudioCellPinDto, StudioLivePreviewDto, StudioProvenanceEdgeDto,
};

#[component]
pub(super) fn LivePreviewSection(
    preview: StudioLivePreviewDto,
    selected_pin: Option<StudioCellPinDto>,
    on_select_pin: Option<EventHandler<StudioCellPinDto>>,
    on_select_column: Option<EventHandler<String>>,
) -> Element {
    let columns: Vec<TableColumn> = preview
        .columns
        .iter()
        .map(|col| TableColumn {
            key: col.name.clone(),
            label: format!("{} ({})", col.name, col.data_type),
            sortable: false,
            width: None,
        })
        .collect();
    let rows: Vec<TableRow> = preview
        .rows
        .iter()
        .map(|row| {
            let cells = preview
                .columns
                .iter()
                .map(|col| row.cells.get(&col.name).cloned().unwrap_or_default())
                .collect();
            let selected = selected_pin
                .as_ref()
                .is_some_and(|pin| pin.row_index == row.row_index);
            TableRow {
                id: row.row_index.to_string(),
                cells,
                selected,
            }
        })
        .collect();
    let first_column = preview.columns.first().map(|col| col.name.clone());
    let row_click = on_select_pin.map(|handler| {
        let fallback_col = first_column.clone().unwrap_or_default();
        EventHandler::new(move |row_id: String| {
            if let Ok(row_index) = row_id.parse::<u64>() {
                if !fallback_col.is_empty() {
                    handler.call(StudioCellPinDto {
                        row_index,
                        column: fallback_col.clone(),
                    });
                }
            }
        })
    });

    rsx! {
        Card {
            variant: CardVariant::Default,
            padding: CardPadding::Small,
            class: "studio-live-preview".to_string(),
            div { class: "studio-section-header",
                span { "Live Preview ({preview.total_row_count} rows)" }
                if preview.dry_run {
                    Badge { variant: BadgeVariant::Info, scale: BadgeSize::Small, "DRY-RUN" }
                }
                if preview.truncated {
                    Badge { variant: BadgeVariant::Warning, scale: BadgeSize::Small, "TRUNCATED" }
                }
            }
            if let Some(col_handler) = on_select_column {
                div { class: "studio-column-selector",
                    for col in preview.columns.iter() {
                        Button {
                            key: "{col.name}",
                            variant: ButtonVariant::Secondary,
                            scale: ButtonSize::Small,
                            onclick: {
                                let name = col.name.clone();
                                move |_| col_handler.call(name.clone())
                            },
                            "{col.name}"
                        }
                    }
                }
            }
            DataTable {
                columns,
                rows,
                on_row_click: row_click,
                variant: TableVariant::Compact,
                has_row_numbers: true,
            }
        }
    }
}

#[component]
pub(super) fn DiagnosticsSection(
    diagnostics: Vec<StudioCellDiagnosticDto>,
    selected_pin: Option<StudioCellPinDto>,
    on_select_pin: Option<EventHandler<StudioCellPinDto>>,
) -> Element {
    rsx! {
        Card {
            variant: CardVariant::Default,
            padding: CardPadding::Small,
            class: "studio-diagnostics".to_string(),
            div { class: "studio-section-title", "Cell-Pinned Diagnostics ({diagnostics.len()})" }
            for (idx, diag) in diagnostics.into_iter().enumerate() {
                DiagnosticItem {
                    key: "{idx}",
                    diag,
                    selected_pin: selected_pin.clone(),
                    on_select_pin,
                }
            }
        }
    }
}

#[component]
fn DiagnosticItem(
    diag: StudioCellDiagnosticDto,
    selected_pin: Option<StudioCellPinDto>,
    on_select_pin: Option<EventHandler<StudioCellPinDto>>,
) -> Element {
    let pin = diag.cell_pin();
    let is_selected = pin.is_some() && pin == selected_pin;
    let badge_variant = if diag.severity.eq_ignore_ascii_case("error") {
        BadgeVariant::Error
    } else if diag.severity.eq_ignore_ascii_case("warning") {
        BadgeVariant::Warning
    } else {
        BadgeVariant::Info
    };
    let rule_label = diag.rule_id.clone().unwrap_or_else(|| diag.code.clone());
    let fix_hint = diag.fix_hint.clone();

    rsx! {
        div {
            class: if is_selected { "studio-diagnostic-item selected" } else { "studio-diagnostic-item" },
            Badge { variant: badge_variant, scale: BadgeSize::Small, "{diag.severity} · {rule_label}" }
            span { class: "studio-diagnostic-message", "{diag.message}" }
            if let Some(hint) = fix_hint {
                span { class: "studio-diagnostic-fix-hint", "Fix: {hint}" }
            }
            if let (Some(cell_pin), Some(handler)) = (pin, on_select_pin) {
                Button {
                    variant: ButtonVariant::Secondary,
                    scale: ButtonSize::Small,
                    onclick: {
                        let target = cell_pin.clone();
                        move |_| handler.call(target.clone())
                    },
                    "Row {cell_pin.row_index} · {cell_pin.column}"
                }
            }
        }
    }
}

#[component]
pub(super) fn ProvenanceSection(
    selected_column: Option<String>,
    edges: Vec<StudioProvenanceEdgeDto>,
) -> Element {
    let heading = match selected_column {
        Some(col) => format!("Cell Provenance Trace ({col})"),
        None => "Cell Provenance Trace".to_string(),
    };
    rsx! {
        Card {
            variant: CardVariant::Default,
            padding: CardPadding::Small,
            class: "studio-provenance".to_string(),
            div { class: "studio-section-title", "{heading}" }
            if edges.is_empty() {
                div { class: "studio-empty-state", "No provenance edges recorded." }
            } else {
                for (idx, edge) in edges.into_iter().enumerate() {
                    div {
                        key: "{idx}",
                        class: "studio-provenance-edge",
                        span { "{edge.source_column} -> {edge.target_column}" }
                        Badge { variant: BadgeVariant::Info, scale: BadgeSize::Small, "{edge.derivation_op}" }
                        if let Some(rule_id) = edge.rule_id {
                            Badge { variant: BadgeVariant::Secondary, scale: BadgeSize::Small, "{rule_id}" }
                        }
                    }
                }
            }
        }
    }
}
