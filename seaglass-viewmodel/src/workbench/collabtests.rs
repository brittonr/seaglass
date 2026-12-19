//! Unit tests for ephemeral presence registry and bidirectional chart cross-filtering.

use std::collections::BTreeMap;

use super::crossfilter::StudioChartCrossFilterState;
use super::cursors::{PresenceCursor, PresenceRegistry, PresenceWindow};

#[test]
fn presence_registry_tracks_human_and_agent_cursors_and_prunes_stale_entries() {
    let mut registry = PresenceRegistry::new(2);
    registry
        .upsert(PresenceCursor {
            peer_id: "peer-1".to_string(),
            display_label: "Alice".to_string(),
            node_id: Some("chart_rev".to_string()),
            column: Some("revenue".to_string()),
            is_agent: false,
            updated_epoch_ms: 1_000,
        })
        .expect("upsert human cursor");
    registry
        .upsert(PresenceCursor {
            peer_id: "agent-1".to_string(),
            display_label: "Copilot".to_string(),
            node_id: Some("filter_1".to_string()),
            column: None,
            is_agent: true,
            updated_epoch_ms: 5_000,
        })
        .expect("upsert agent cursor");
    assert_eq!(registry.len(), 2);

    // Bounded capacity evicts the oldest peer when a 3rd peer joins.
    registry
        .upsert(PresenceCursor {
            peer_id: "peer-2".to_string(),
            display_label: "Bob".to_string(),
            node_id: None,
            column: Some("region".to_string()),
            is_agent: false,
            updated_epoch_ms: 8_000,
        })
        .expect("upsert third peer");
    assert_eq!(registry.len(), 2);

    let active = registry.active_cursors(PresenceWindow {
        now_epoch_ms: 10_000,
        ttl_ms: 3_000,
    });
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].peer_id, "peer-2");

    let pruned = registry.prune_stale(PresenceWindow {
        now_epoch_ms: 10_000,
        ttl_ms: 3_000,
    });
    assert_eq!(pruned, 1);
    assert_eq!(registry.len(), 1);
}

#[test]
fn cross_filter_links_chart_brush_to_table_rows_and_promotes_with_undo() {
    let mut state = StudioChartCrossFilterState::new();
    let rows = vec![
        BTreeMap::from([
            ("region".to_string(), "North".to_string()),
            ("amount".to_string(), "15".to_string()),
        ]),
        BTreeMap::from([
            ("region".to_string(), "South".to_string()),
            ("amount".to_string(), "25".to_string()),
        ]),
        BTreeMap::from([
            ("region".to_string(), "North".to_string()),
            ("amount".to_string(), "90".to_string()),
        ]),
    ];

    state
        .set_chart_brush(
            "chart_hist".to_string(),
            seaglass_kernel::chart::ChartBrushSelection {
                column: "amount".to_string(),
                min_value: Some(10.0),
                max_value: Some(50.0),
                categories: Vec::new(),
            },
        )
        .expect("numeric brush valid");
    assert_eq!(state.filter_row_indices(&rows), vec![0, 1]);

    state
        .set_chart_brush(
            "chart_bar".to_string(),
            seaglass_kernel::chart::ChartBrushSelection {
                column: "region".to_string(),
                min_value: None,
                max_value: None,
                categories: vec!["North".to_string()],
            },
        )
        .expect("category brush valid");
    assert_eq!(state.filter_row_indices(&rows), vec![0]);

    let promoted = state
        .promote_chart_brush("chart_hist")
        .expect("promote brush");
    assert_eq!(promoted.predicate_sql, "amount >= 10 AND amount <= 50");
    assert_eq!(state.promoted_filters.len(), 1);

    let undone = state.undo_last_promotion();
    assert_eq!(undone, Some(promoted));
    assert_eq!(state.promoted_filters.len(), 0);

    state.set_table_selection(vec![2, 0, 2], Some("amount".to_string()));
    assert_eq!(state.selected_table_rows, vec![0, 2]);
    assert_eq!(state.selected_table_column.as_deref(), Some("amount"));
}
