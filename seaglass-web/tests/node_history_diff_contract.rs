const HISTORY_PANEL_SOURCE: &str = include_str!("../src/components/command/history/panel.rs");

const REQUIRED_NODE_HISTORY_TERMS: &[&str] = &[
    "data-testid\": \"node-history-diff-panel",
    "data-testid\": \"node-history-selected-node",
    "data-testid\": \"node-history-timeline-entry-",
    "data-testid\": \"node-history-global-link-",
    "data-testid\": \"node-history-diff-summary-",
    "data-testid\": \"node-history-diff-row-",
    "aria-label\": \"Selected node command history and diffs",
];
const BROKEN_HISTORY_SAMPLE: &str = r#"
fn NodeHistoryFocus() {
    rsx! { div { class: "history" } }
}
"#;

#[test]
fn node_history_diff_panel_exposes_stable_selectors() {
    let missing = missing_terms(HISTORY_PANEL_SOURCE, REQUIRED_NODE_HISTORY_TERMS);

    assert_eq!(
        missing.len(),
        0,
        "node history/diff panel is missing selector contract terms: {missing:?}"
    );
}

#[test]
fn node_history_diff_contract_rejects_missing_panel_terms() {
    let missing = missing_terms(BROKEN_HISTORY_SAMPLE, REQUIRED_NODE_HISTORY_TERMS);

    assert_eq!(missing.len(), REQUIRED_NODE_HISTORY_TERMS.len());
}

fn missing_terms<'a>(source: &str, terms: &'a [&'a str]) -> Vec<&'a str> {
    terms
        .iter()
        .copied()
        .filter(|term| !source.contains(term))
        .collect()
}
