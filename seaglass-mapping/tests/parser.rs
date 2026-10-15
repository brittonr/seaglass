#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_mapping::parser::MappingParser;

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

#[test]
fn generate_template_matching_fields() {
    let source = vec!["name".to_string(), "age".to_string()];
    let target = vec!["name".to_string(), "age".to_string()];
    let template = MappingParser::generate_template(source, target);

    assert!(template.contains("M.rename \"name\" \"name\""));
    assert!(template.contains("M.rename \"age\" \"age\""));
    assert!(!template.contains("Unmatched"));
}

#[test]
fn generate_template_unmatched_target_fields() {
    let source = vec!["first_name".to_string()];
    let target = vec!["first_name".to_string(), "email".to_string()];
    let template = MappingParser::generate_template(source, target);

    assert!(template.contains("M.rename \"first_name\" \"first_name\""));
    assert!(template.contains("# Unmatched target fields:"));
    assert!(template.contains("# M.rename \"?\" \"email\""));
}

#[test]
fn generate_template_no_matches() {
    let source = vec!["a".to_string()];
    let target = vec!["x".to_string(), "y".to_string()];
    let template = MappingParser::generate_template(source, target);

    assert!(template.contains("# Unmatched target fields:"));
    assert!(template.contains("# M.rename \"?\" \"x\""));
    assert!(template.contains("# M.rename \"?\" \"y\""));
}

#[test]
fn generate_template_empty_fields() {
    let template = MappingParser::generate_template(vec![], vec![]);
    assert!(template.contains("# Add mappings here"));
}

#[test]
fn generate_template_has_nickel_structure() {
    let source = vec!["col".to_string()];
    let target = vec!["col".to_string()];
    let template = MappingParser::generate_template(source, target);

    assert!(template.contains("let M ="));
    assert!(template.contains("metadata ="));
    assert!(template.contains("mappings = ["));
}

#[test]
fn generate_template_escapes_special_chars() {
    let source = vec!["col\"name".to_string()];
    let target = vec!["col\"name".to_string()];
    let template = MappingParser::generate_template(source, target);

    assert!(template.contains("col\\\"name"));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn extract_fields_from_schema_json() {
    use std::io::Write;

    let dir = must_ok(tempfile::tempdir(), "create temporary schema directory");
    let schema_path = dir.path().join("schema.json");
    let mut file = must_ok(
        std::fs::File::create(&schema_path),
        "create temporary schema file",
    );
    must_ok(
        writeln!(
            file,
            r#"{{"properties": {{"name": {{"type": "string"}}, "age": {{"type": "integer"}}}}}}"#
        ),
        "write temporary schema file",
    );

    let fields = must_ok(
        seaglass_mapping::parser::extract_fields_from_schema(&schema_path),
        "extract schema fields from json schema",
    );
    assert_eq!(fields.len(), 2);
    assert!(fields.contains(&"name".to_string()));
    assert!(fields.contains(&"age".to_string()));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn extract_fields_empty_schema() {
    use std::io::Write;

    let dir = must_ok(
        tempfile::tempdir(),
        "create temporary empty-schema directory",
    );
    let schema_path = dir.path().join("empty.json");
    let mut file = must_ok(
        std::fs::File::create(&schema_path),
        "create empty schema file",
    );
    must_ok(writeln!(file, "{{}}"), "write empty schema file");

    let fields = must_ok(
        seaglass_mapping::parser::extract_fields_from_schema(&schema_path),
        "extract fields from empty schema",
    );
    assert!(fields.is_empty());
}
