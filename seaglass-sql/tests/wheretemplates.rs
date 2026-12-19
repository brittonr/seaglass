#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for WHERE clause templates — static template data integrity

#[test]
fn templates_not_empty() {
    assert!(!seaglass_sql::where_templates::WHERE_TEMPLATES.is_empty());
}

#[test]
fn all_templates_have_required_fields() {
    for template in seaglass_sql::where_templates::WHERE_TEMPLATES {
        assert!(!template.name.is_empty(), "name should not be empty");
        assert!(!template.pattern.is_empty(), "pattern should not be empty");
        assert!(
            !template.description.is_empty(),
            "description should not be empty"
        );
        assert!(
            !template.category.is_empty(),
            "category should not be empty"
        );
    }
}

#[test]
fn templates_contain_placeholder_braces() {
    for template in seaglass_sql::where_templates::WHERE_TEMPLATES {
        // Every pattern should have at least one {placeholder}
        assert!(
            template.pattern.contains('{'),
            "template '{}' pattern should contain placeholders: {}",
            template.name,
            template.pattern
        );
    }
}

#[test]
fn categories_are_known() {
    let valid_categories = ["Range", "Text", "Null", "List", "Complex"];
    for template in seaglass_sql::where_templates::WHERE_TEMPLATES {
        assert!(
            valid_categories.contains(&template.category),
            "template '{}' has unknown category: {}",
            template.name,
            template.category,
        );
    }
}

#[test]
fn null_category_templates_use_null_keyword() {
    for template in seaglass_sql::where_templates::WHERE_TEMPLATES
        .iter()
        .filter(|t| t.category == "Null")
    {
        assert!(
            template.pattern.contains("NULL"),
            "Null category template '{}' should contain NULL keyword",
            template.name
        );
    }
}

#[test]
fn text_category_templates_use_matches() {
    for template in seaglass_sql::where_templates::WHERE_TEMPLATES
        .iter()
        .filter(|t| t.category == "Text")
    {
        assert!(
            template.pattern.contains("MATCHES"),
            "Text category template '{}' should use MATCHES",
            template.name
        );
    }
}

#[test]
fn list_category_templates_use_in() {
    for template in seaglass_sql::where_templates::WHERE_TEMPLATES
        .iter()
        .filter(|t| t.category == "List")
    {
        assert!(
            template.pattern.contains("IN"),
            "List category template '{}' should use IN",
            template.name
        );
    }
}

#[test]
fn unique_template_names() {
    let mut names: Vec<&str> = seaglass_sql::where_templates::WHERE_TEMPLATES
        .iter()
        .map(|t| t.name)
        .collect();
    let original_len = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), original_len, "template names should be unique");
}

/// Fill a text template's placeholders for a column named `name`.
fn text_condition(template_name: &str, fragment: &str) -> String {
    let template = seaglass_sql::where_templates::WHERE_TEMPLATES
        .iter()
        .find(|template| template.name == template_name);
    assert!(template.is_some(), "template {template_name} should exist");
    template.map_or_else(String::new, |template| {
        template
            .pattern
            .replace("{column}", "name")
            .replace("{prefix}", fragment)
            .replace("{suffix}", fragment)
            .replace("{substring}", fragment)
    })
}

fn satisfied(condition: &str, value: &str) -> bool {
    let row = std::collections::HashMap::from([(
        "name".to_string(),
        seaglass_sql::adapters::AdapterValue::String(value.to_string()),
    )]);
    seaglass_sql::adapters::ValidationAdapter::new()
        .validate_row(condition, &row)
        .is_ok_and(|valid| valid)
}

#[test]
fn text_templates_select_the_values_their_names_describe() {
    // MATCHES compares the whole value, so each template spells out the rest.
    let starts = text_condition("Starts With", "Al");
    assert!(satisfied(&starts, "Alice"));
    assert!(!satisfied(&starts, "Malice"));

    let ends = text_condition("Ends With", "ice");
    assert!(satisfied(&ends, "Alice"));
    assert!(!satisfied(&ends, "Iceman"));

    let contains = text_condition("Contains", "lic");
    assert!(satisfied(&contains, "Malice"));
    assert!(!satisfied(&contains, "Bob"));
}
