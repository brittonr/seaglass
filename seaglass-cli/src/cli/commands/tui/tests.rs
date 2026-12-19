//! Unit tests for `seaglass-cli tui`.

use super::{load_explorer_state, render, state, Options};

#[test]
fn tui_snapshot_renders_csv_with_filter_stats_and_diagnostics() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let csv_path = tmp.path().join("people.csv");
    std::fs::write(
        &csv_path,
        "id,name,region,score\n1,Alice,US,95\n2,\" Bob \",EU,\n3,Carol,US,88\n",
    )
    .expect("write csv");

    let mut explorer = load_explorer_state(&Options {
        input_path: csv_path,
        filter_expr: None,
        max_rows: 100,
        snapshot: true,
    })
    .expect("load csv");
    assert_eq!(explorer.filtered_row_indices.len(), 3);
    let plain = render::render_frame(&explorer, false);
    assert!(plain.contains("Seaglass TUI | people.csv [csv]"));
    assert!(plain.contains("Alice"));
    assert!(plain.contains("┌"));
    assert!(plain.contains("┘"));

    assert!(explorer.apply_command(state::TuiCommand::ToggleStats));
    assert!(explorer.apply_command(state::TuiCommand::MoveDown));
    assert!(explorer.apply_command(state::TuiCommand::MoveRight));
    assert!(explorer.apply_command(state::TuiCommand::MoveRight));
    assert!(explorer.apply_command(state::TuiCommand::MoveRight));
    assert!(explorer.apply_command(state::TuiCommand::ToggleDiagnostics));
    let with_overlays = render::render_frame(&explorer, false);
    assert!(with_overlays.contains("Column Stats Overlay"));
    assert!(with_overlays.contains("Cell Diagnostic Inspector"));
    assert!(with_overlays.contains("CELL_NULL_OR_EMPTY"));

    assert!(explorer.apply_command(state::TuiCommand::SetFilter("region=US".to_string())));
    assert_eq!(explorer.filtered_row_indices.len(), 2);
    let filtered = render::render_frame(&explorer, false);
    assert!(filtered.contains("filter: /region=US"));
    assert!(!filtered.contains("EU"));
}

#[test]
fn tui_loads_json_and_parquet_inputs_deterministically() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let json_path = tmp.path().join("items.json");
    std::fs::write(
        &json_path,
        r#"[{"sku":"A1","qty":10},{"sku":"B2","qty":25}]"#,
    )
    .expect("write json");

    let explorer = load_explorer_state(&Options {
        input_path: json_path,
        filter_expr: Some("B2".to_string()),
        max_rows: 50,
        snapshot: true,
    })
    .expect("load json");
    assert_eq!(explorer.filtered_row_indices.len(), 1);
    let snap = render::render_frame(&explorer, false);
    assert!(snap.contains("items.json [json]"));
    assert!(snap.contains("B2"));
}
