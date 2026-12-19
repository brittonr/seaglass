#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_config_nickel::templates::{
    generate_template, list_templates, parse_template_name, TemplateKind,
};

#[test]
fn list_templates_has_three() {
    let templates = list_templates();
    assert_eq!(templates.len(), 3);
}

#[test]
fn list_templates_names_match() {
    let templates = list_templates();
    let names: Vec<&str> = templates.iter().map(|t| t.name).collect();
    assert!(names.contains(&"Basic"));
    assert!(names.contains(&"Composed"));
    assert!(names.contains(&"Parameterized"));
}

#[test]
fn parse_template_name_basic() {
    assert_eq!(parse_template_name("basic"), Some(TemplateKind::Basic));
    assert_eq!(parse_template_name("Basic"), Some(TemplateKind::Basic));
    assert_eq!(parse_template_name("BASIC"), Some(TemplateKind::Basic));
}

#[test]
fn parse_template_name_composed() {
    assert_eq!(
        parse_template_name("composed"),
        Some(TemplateKind::Composed)
    );
}

#[test]
fn parse_template_name_parameterized() {
    assert_eq!(
        parse_template_name("parameterized"),
        Some(TemplateKind::Parameterized)
    );
}

#[test]
fn parse_template_name_unknown() {
    assert_eq!(parse_template_name("nonexistent"), None);
    assert_eq!(parse_template_name(""), None);
}

#[test]
fn generate_basic_template_is_nickel() {
    let template = generate_template(TemplateKind::Basic);
    assert!(template.contains("version"));
    assert!(template.contains("pipeline"));
    assert!(template.contains("Trim"));
}

#[test]
fn generate_composed_template_has_imports() {
    let template = generate_template(TemplateKind::Composed);
    assert!(template.contains("import"));
    assert!(template.contains("transforms.ncl"));
}

#[test]
fn generate_parameterized_template_has_columns() {
    let template = generate_template(TemplateKind::Parameterized);
    assert!(template.contains("columns"));
    assert!(template.contains("std.array.map_with_index"));
}

#[test]
fn all_templates_non_empty() {
    for kind in [
        TemplateKind::Basic,
        TemplateKind::Composed,
        TemplateKind::Parameterized,
    ] {
        let template = generate_template(kind);
        assert!(
            !template.is_empty(),
            "template {:?} should not be empty",
            kind
        );
        assert!(
            template.len() > 50,
            "template {:?} should have substantial content",
            kind
        );
    }
}
