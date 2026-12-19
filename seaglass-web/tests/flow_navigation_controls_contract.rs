const CONTROLS_VIEW_SOURCE: &str = include_str!("../src/flow/components/controls/view.rs");

const REQUIRED_SELECTORS: &[&str] = &[
    "data-testid\": \"node-navigation-panel",
    "data-testid\": \"node-navigation-search",
    "test_id: \"node-navigation-filter-all",
    "test_id: \"node-navigation-filter-running",
    "test_id: \"node-navigation-filter-completed",
    "test_id: \"node-navigation-filter-error",
    "data-testid\": \"node-navigation-jump-upstream",
    "data-testid\": \"node-navigation-jump-downstream",
    "data-testid\": \"node-navigation-results",
    "data-testid\": \"node-navigation-minimap",
];
const REQUIRED_LABELS: &[&str] = &[
    "aria-label\": \"Node graph navigation",
    "aria-label\": \"Search node graph by name, type, or status",
    "aria-label\": \"Jump to upstream node",
    "aria-label\": \"Jump to downstream node",
    "aria-label\": \"Node graph overview minimap",
];
const BROKEN_CONTROL_SAMPLE: &str = r#"
fn NavigationPanel() {
    rsx! { div { class: "node-navigation-panel" } }
}
"#;

#[test]
fn flow_navigation_controls_expose_stable_selectors_and_labels() {
    assert_required_terms_present(CONTROLS_VIEW_SOURCE, REQUIRED_SELECTORS);
    assert_required_terms_present(CONTROLS_VIEW_SOURCE, REQUIRED_LABELS);
}

#[test]
fn flow_navigation_contract_rejects_missing_accessible_controls() {
    let missing_selectors = missing_terms(BROKEN_CONTROL_SAMPLE, REQUIRED_SELECTORS);
    let missing_labels = missing_terms(BROKEN_CONTROL_SAMPLE, REQUIRED_LABELS);

    assert_ne!(missing_selectors.len(), 0);
    assert_ne!(missing_labels.len(), 0);
}

fn assert_required_terms_present(source: &str, terms: &[&str]) {
    let missing = missing_terms(source, terms);
    assert_eq!(
        missing.len(),
        0,
        "flow navigation controls are missing contract terms: {missing:?}"
    );
}

fn missing_terms<'a>(source: &str, terms: &'a [&'a str]) -> Vec<&'a str> {
    terms
        .iter()
        .copied()
        .filter(|term| !source.contains(term))
        .collect()
}
