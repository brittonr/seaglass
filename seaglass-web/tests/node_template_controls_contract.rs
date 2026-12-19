const CONTROLS_VIEW_SOURCE: &str = include_str!("../src/flow/components/controls/view.rs");
const TEMPLATE_MODEL_SOURCE: &str =
    include_str!("../../seaglass-display-model/src/node_templates.rs");
const TEMPLATE_COMMAND_ADAPTER_SOURCE: &str = include_str!("../src/services/state/node.rs");

const TEMPLATE_CONTROL_TERMS: &[&str] = &[
    "data-testid\": \"node-template-panel",
    "data-testid\": \"node-template-search",
    "data-testid\": \"node-template-results",
    "data-testid\": \"node-template-result-{template_id}",
    "aria-label\": \"Add node from template",
    "aria-label\": \"Search add node templates",
    "data-template-category\": \"{category}",
];
const TEMPLATE_CATALOG_TERMS: &[&str] = &[
    "const TEMPLATE_BLANK_ID",
    "const TEMPLATE_SOURCE_ID",
    "const TEMPLATE_CLEANUP_ID",
    "const TEMPLATE_VALIDATION_ID",
    "const TEMPLATE_JOIN_ID",
    "const TEMPLATE_SQL_ID",
    "const TEMPLATE_EXPORT_ID",
    "MissingShellInput",
    "MissingTransformMetadata",
];
const TEMPLATE_COMMAND_ADAPTER_TERMS: &[&str] = &[
    "pub fn add_template_with_commands",
    "expand_node_template(request)",
    "map_err(template_expansion_error)?",
    "execute_command(command",
];
const BROKEN_CONTROL_SAMPLE: &str = r#"
fn NodeTemplatePanel() {
    rsx! { div { class: "node-template-panel" } }
}
"#;

#[test]
fn node_template_controls_expose_searchable_add_node_affordances() {
    assert_required_terms_present(CONTROLS_VIEW_SOURCE, TEMPLATE_CONTROL_TERMS);
    assert_required_terms_present(TEMPLATE_MODEL_SOURCE, TEMPLATE_CATALOG_TERMS);
    assert_required_terms_present(
        TEMPLATE_COMMAND_ADAPTER_SOURCE,
        TEMPLATE_COMMAND_ADAPTER_TERMS,
    );

    let adapter_body = TEMPLATE_COMMAND_ADAPTER_SOURCE
        .split("pub fn add_template_with_commands")
        .nth(1)
        .expect("template adapter body should exist");
    let expansion_index = adapter_body
        .find("expand_node_template(request)")
        .expect("adapter expands before mutation");
    let execute_index = adapter_body
        .find("execute_command(command")
        .expect("adapter executes command after expansion");
    assert!(expansion_index < execute_index);
}

#[test]
fn node_template_contract_rejects_missing_search_and_catalog_terms() {
    let missing_controls = missing_terms(BROKEN_CONTROL_SAMPLE, TEMPLATE_CONTROL_TERMS);
    let missing_catalog = missing_terms(BROKEN_CONTROL_SAMPLE, TEMPLATE_CATALOG_TERMS);
    let missing_adapter = missing_terms(BROKEN_CONTROL_SAMPLE, TEMPLATE_COMMAND_ADAPTER_TERMS);

    assert_ne!(missing_controls.len(), 0);
    assert_ne!(missing_catalog.len(), 0);
    assert_ne!(missing_adapter.len(), 0);
}

fn assert_required_terms_present(source: &str, terms: &[&str]) {
    let missing = missing_terms(source, terms);
    assert_eq!(
        missing.len(),
        0,
        "node template surface is missing contract terms: {missing:?}"
    );
}

fn missing_terms<'a>(source: &str, terms: &'a [&'a str]) -> Vec<&'a str> {
    terms
        .iter()
        .copied()
        .filter(|term| !source.contains(term))
        .collect()
}
