//! Pure mappers bridging `seaglass_kernel::chart` + daemon collab DTOs into `seaglass-ui` state.

const MAX_SAFE_COUNT_U32: u32 = 1_000_000_000;

/// Convert a UI `ChartKind` into `seaglass_kernel::chart::ChartKind`.
pub const fn map_ui_kind_to_kernel(
    kind: seaglass_ui::components::charts::ChartKind,
) -> seaglass_kernel::chart::ChartKind {
    match kind {
        seaglass_ui::components::charts::ChartKind::Histogram => {
            seaglass_kernel::chart::ChartKind::Histogram
        }
        seaglass_ui::components::charts::ChartKind::Bar => seaglass_kernel::chart::ChartKind::Bar,
        seaglass_ui::components::charts::ChartKind::Line => seaglass_kernel::chart::ChartKind::Line,
        seaglass_ui::components::charts::ChartKind::Scatter => {
            seaglass_kernel::chart::ChartKind::Scatter
        }
        seaglass_ui::components::charts::ChartKind::BoxPlot => {
            seaglass_kernel::chart::ChartKind::BoxPlot
        }
        seaglass_ui::components::charts::ChartKind::Heatmap => {
            seaglass_kernel::chart::ChartKind::Heatmap
        }
    }
}

/// Convert a `seaglass_kernel::chart::ChartKind` into a UI `ChartKind`.
pub const fn map_kernel_kind_to_ui(
    kind: seaglass_kernel::chart::ChartKind,
) -> seaglass_ui::components::charts::ChartKind {
    match kind {
        seaglass_kernel::chart::ChartKind::Histogram => {
            seaglass_ui::components::charts::ChartKind::Histogram
        }
        seaglass_kernel::chart::ChartKind::Bar => seaglass_ui::components::charts::ChartKind::Bar,
        seaglass_kernel::chart::ChartKind::Line => seaglass_ui::components::charts::ChartKind::Line,
        seaglass_kernel::chart::ChartKind::Scatter => {
            seaglass_ui::components::charts::ChartKind::Scatter
        }
        seaglass_kernel::chart::ChartKind::BoxPlot => {
            seaglass_ui::components::charts::ChartKind::BoxPlot
        }
        seaglass_kernel::chart::ChartKind::Heatmap => {
            seaglass_ui::components::charts::ChartKind::Heatmap
        }
    }
}

/// Convert a UI `ChartSpec` into `seaglass_kernel::chart::ChartSpec`.
pub fn map_ui_spec_to_kernel(
    spec: &seaglass_ui::components::charts::ChartSpec,
) -> seaglass_kernel::chart::ChartSpec {
    seaglass_kernel::chart::ChartSpec {
        id: spec.id.clone(),
        title: spec.title.clone(),
        kind: map_ui_kind_to_kernel(spec.kind),
        x_column: spec.x_column.clone(),
        y_column: spec.y_column.clone(),
        group_column: spec.group_column.clone(),
        max_bins: spec.max_bins,
        max_points: spec.max_points,
    }
}

/// Convert a `seaglass_kernel::chart::ChartSpec` into a UI `ChartSpec`.
pub fn map_kernel_spec_to_ui(
    spec: &seaglass_kernel::chart::ChartSpec,
) -> seaglass_ui::components::charts::ChartSpec {
    seaglass_ui::components::charts::ChartSpec {
        id: spec.id.clone(),
        title: spec.title.clone(),
        kind: map_kernel_kind_to_ui(spec.kind),
        x_column: spec.x_column.clone(),
        y_column: spec.y_column.clone(),
        group_column: spec.group_column.clone(),
        max_bins: spec.max_bins,
        max_points: spec.max_points,
    }
}

/// Convert an active UI `ChartBrushState` into `seaglass_kernel::chart::ChartBrushSelection`.
pub fn map_ui_brush_to_kernel(
    brush: &seaglass_ui::components::charts::ChartBrushState,
) -> Option<seaglass_kernel::chart::ChartBrushSelection> {
    if !brush.is_active {
        return None;
    }
    Some(seaglass_kernel::chart::ChartBrushSelection {
        column: brush.column.clone(),
        min_value: brush.min_value,
        max_value: brush.max_value,
        categories: brush.categories.clone(),
    })
}

/// Map a `seaglass_kernel::chart::ChartAggregationResult` into UI `ChartSeriesData`.
pub fn map_kernel_series_to_ui(
    result: &seaglass_kernel::chart::ChartAggregationResult,
) -> seaglass_ui::components::charts::ChartSeriesData {
    debug_assert!(result.valid_rows <= result.total_rows || result.total_rows == 0);
    let mut series = seaglass_ui::components::charts::ChartSeriesData {
        bins: Vec::new(),
        points: Vec::new(),
        box_groups: Vec::new(),
        heatmap_cells: Vec::new(),
        total_rows: result.total_rows,
        is_downsampled: result.downsampled,
    };
    match &result.series {
        seaglass_kernel::chart::ChartDataSeries::Histogram { bins } => {
            series.bins = bins
                .iter()
                .map(|bin| seaglass_ui::components::charts::ChartBin {
                    label: format!("{:.2}-{:.2}", bin.bin_start, bin.bin_end),
                    lower_bound: Some(bin.bin_start),
                    upper_bound: Some(bin.bin_end),
                    count: bin.count,
                })
                .collect();
        }
        seaglass_kernel::chart::ChartDataSeries::Bar { entries } => {
            series.bins = entries
                .iter()
                .map(|entry| seaglass_ui::components::charts::ChartBin {
                    label: entry.category.clone(),
                    lower_bound: None,
                    upper_bound: None,
                    count: entry.count,
                })
                .collect();
        }
        seaglass_kernel::chart::ChartDataSeries::Line { points }
        | seaglass_kernel::chart::ChartDataSeries::Scatter { points } => {
            series.points = map_kernel_points(points);
        }
        seaglass_kernel::chart::ChartDataSeries::BoxPlot { groups } => {
            series.box_groups = map_kernel_box_groups(groups);
        }
        seaglass_kernel::chart::ChartDataSeries::Heatmap { cells, .. } => {
            series.heatmap_cells = map_kernel_heatmap_cells(cells);
        }
    }
    debug_assert_eq!(series.total_rows, result.total_rows);
    series
}

fn map_kernel_points(
    points: &[seaglass_kernel::chart::ChartPoint],
) -> Vec<seaglass_ui::components::charts::ChartPoint> {
    points
        .iter()
        .map(|point| seaglass_ui::components::charts::ChartPoint {
            x: point.x,
            y: point.y,
            label: point.label.clone(),
            group: None,
        })
        .collect()
}

fn map_kernel_box_groups(
    groups: &[seaglass_kernel::chart::BoxPlotQuantiles],
) -> Vec<seaglass_ui::components::charts::BoxPlotGroup> {
    groups
        .iter()
        .map(|group| seaglass_ui::components::charts::BoxPlotGroup {
            group: group.group.clone(),
            min: group.min,
            q1: group.q1,
            median: group.median,
            q3: group.q3,
            max: group.max,
            count: group.count,
        })
        .collect()
}

fn map_kernel_heatmap_cells(
    cells: &[seaglass_kernel::chart::HeatmapCell],
) -> Vec<seaglass_ui::components::charts::HeatmapCell> {
    cells
        .iter()
        .map(|cell| seaglass_ui::components::charts::HeatmapCell {
            x_label: format!("{:.1}-{:.1}", cell.x_start, cell.x_end),
            y_label: format!("{:.1}-{:.1}", cell.y_start, cell.y_end),
            value: u64_to_f64(cell.count),
        })
        .collect()
}

/// Apply a daemon `POST /charts/aggregate` response to `ChartStudioState`.
pub fn map_aggregate_response_to_ui_state(
    state: &mut seaglass_ui::components::charts::ChartStudioState,
    response: &super::wire::DaemonChartAggregateResponseDto,
) {
    debug_assert_ne!(response.result.spec.x_column.len(), 0);
    state.spec = map_kernel_spec_to_ui(&response.result.spec);
    state.series = map_kernel_series_to_ui(&response.result);
    state.vega_lite_json = serde_json::to_string_pretty(&response.vega_lite).ok();
    if let Some(promo) = &response.brush_promotion {
        let min_value = state.brush.as_ref().and_then(|brush| brush.min_value);
        let max_value = state.brush.as_ref().and_then(|brush| brush.max_value);
        let categories = state
            .brush
            .as_ref()
            .map(|brush| brush.categories.clone())
            .unwrap_or_default();
        state.promoted_filter = Some(seaglass_ui::components::charts::PromotedFilterPredicate {
            column: promo.column.clone(),
            min_value,
            max_value,
            categories,
            predicate_sql: promo.predicate_sql.clone(),
            nickel_snippet: promo.nickel_snippet.clone(),
        });
    }
    state.is_loading = false;
    debug_assert!(!state.is_loading);
}

/// Convert daemon ephemeral presence cursors into bounded, redacted UI `PresenceBadge` pills.
pub fn map_presence_response_to_badges(
    response: &super::wire::DaemonPresenceResponseDto,
) -> Vec<seaglass_ui::components::charts::PresenceBadge> {
    let raw: Vec<seaglass_ui::components::charts::PresenceBadge> = response
        .active_peers
        .iter()
        .map(|peer| seaglass_ui::components::charts::PresenceBadge {
            peer_id: peer.peer_id.clone(),
            display_label: peer.display_label.clone(),
            node_id: peer.node_id.clone(),
            column: peer.column.clone(),
            is_agent: peer.is_agent,
            updated_epoch_ms: peer.updated_epoch_ms,
        })
        .collect();
    seaglass_ui::components::charts::sanitize_presence_badges(&raw)
}

/// Map a daemon share-ticket scope DTO into a UI `ShareTicketScopeView`.
pub const fn map_share_ticket_scope_to_ui(
    scope: super::wire::DaemonShareTicketScopeDto,
) -> seaglass_ui::components::charts::ShareTicketScopeView {
    if matches!(
        scope,
        super::wire::DaemonShareTicketScopeDto::ReadOnlyDashboard
    ) {
        seaglass_ui::components::charts::ShareTicketScopeView::ReadOnlyDashboard
    } else if matches!(
        scope,
        super::wire::DaemonShareTicketScopeDto::InteractiveFilter
    ) {
        seaglass_ui::components::charts::ShareTicketScopeView::InteractiveFilter
    } else {
        seaglass_ui::components::charts::ShareTicketScopeView::CollaboratorEdit
    }
}

/// Convert daemon share-ticket list entries into UI `ShareTicketBadge` summaries.
pub fn map_share_tickets_to_badges(
    entries: &[super::wire::DaemonShareTicketListEntryDto],
) -> Vec<seaglass_ui::components::charts::ShareTicketBadge> {
    entries
        .iter()
        .map(|entry| seaglass_ui::components::charts::ShareTicketBadge {
            ticket_id: entry.claims.ticket_id.clone(),
            doc_id: entry.claims.doc_id.clone(),
            scope: map_share_ticket_scope_to_ui(entry.claims.scope),
            expires_epoch_secs: entry.claims.expires_epoch_secs,
            is_revoked: entry.is_revoked,
        })
        .collect()
}

pub(super) fn u64_to_f64(count: u64) -> f64 {
    match u32::try_from(count) {
        Ok(val) => f64::from(val.min(MAX_SAFE_COUNT_U32)),
        Err(_) => f64::from(MAX_SAFE_COUNT_U32),
    }
}
