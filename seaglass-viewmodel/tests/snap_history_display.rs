#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{TimeZone, Utc};
use insta::assert_debug_snapshot;
use seaglass_ui_model::history::HistoryActionType;
use seaglass_viewmodel::commands::history::CommandEntry;
use seaglass_viewmodel::display::history_display::*;

fn make_timeline() -> Vec<CommandEntry> {
    let ts = Utc.with_ymd_and_hms(2025, 1, 15, 10, 30, 0).unwrap();
    debug_assert_eq!(ts.to_rfc3339(), "2025-01-15T10:30:00+00:00");

    let entries = vec![
        CommandEntry {
            timestamp: ts,
            description: "Loaded customers.csv".to_string(),
            action_type: HistoryActionType::FileLoaded,
            affected_node_id: Some("node_1".to_string()),
        },
        CommandEntry {
            timestamp: ts,
            description: "Added Trim transformation".to_string(),
            action_type: HistoryActionType::TransformationAdded,
            affected_node_id: Some("node_1".to_string()),
        },
        CommandEntry {
            timestamp: ts,
            description: "Connected Input → Transform".to_string(),
            action_type: HistoryActionType::ConnectionCreated,
            affected_node_id: None,
        },
        CommandEntry {
            timestamp: ts,
            description: "Removed duplicate node".to_string(),
            action_type: HistoryActionType::NodeRemoved,
            affected_node_id: Some("node_3".to_string()),
        },
    ];
    debug_assert!(!entries.is_empty());
    debug_assert!(entries.iter().all(|entry| entry.timestamp == ts));
    entries
}

// ---------- action_type_icon ----------

#[test]
fn action_type_icons_all() {
    let types = [
        HistoryActionType::NodeAdded,
        HistoryActionType::NodeRemoved,
        HistoryActionType::NodeModified,
        HistoryActionType::NodeMoved,
        HistoryActionType::TransformationAdded,
        HistoryActionType::TransformationRemoved,
        HistoryActionType::TransformationModified,
        HistoryActionType::ConnectionCreated,
        HistoryActionType::ConnectionRemoved,
        HistoryActionType::ValidationModified,
        HistoryActionType::FileLoaded,
        HistoryActionType::DataImported,
        HistoryActionType::PipelineImported,
        HistoryActionType::Initial,
    ];
    debug_assert!(!types.is_empty());
    debug_assert!(matches!(types.first(), Some(&HistoryActionType::NodeAdded)));

    let icons: Vec<_> = types.iter().map(action_type_icon).collect();
    debug_assert_eq!(icons.len(), types.len());
    debug_assert!(icons.iter().all(|icon| !icon.is_empty()));
    assert_debug_snapshot!(icons);
}

// ---------- entry_css_class ----------

#[test]
fn entry_css_classes() {
    assert_debug_snapshot!("css_normal", entry_css_class(false, false));
    assert_debug_snapshot!("css_current", entry_css_class(true, false));
    assert_debug_snapshot!("css_selected", entry_css_class(false, true));
    assert_debug_snapshot!("css_current_selected", entry_css_class(true, true));
}

// ---------- format_history_export ----------

#[test]
fn history_export_format() {
    let timeline = make_timeline();
    let val = format_history_export(&timeline);
    debug_assert!(!val.is_empty());
    assert_debug_snapshot!(val);
}
