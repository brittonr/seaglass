#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_transformations::factory::TransformationFactory;
use seaglass_transformations::init::init_builtin_transformations;
use seaglass_transformations::registry::list_transformations;
use std::sync::Once;

static INIT: Once = Once::new();

fn ensure_registry() {
    INIT.call_once(|| {
        init_builtin_transformations();
    });
}

#[test]
fn create_uppercase_transformation() {
    ensure_registry();
    let result = TransformationFactory::create_transformation("UpperCase", "name", "", ",");
    assert!(result.is_ok());
    let Ok(transformation) = result else {
        return;
    };
    assert_eq!(transformation.column, "name");
}

#[test]
fn create_replace_transformation() {
    ensure_registry();
    let result =
        TransformationFactory::create_transformation("Replace", "col", "from=old,to=new", ",");
    assert!(result.is_ok());
}

#[test]
fn available_transformations_not_empty() {
    ensure_registry();
    let available = TransformationFactory::get_available_transformations();
    assert!(!available.is_empty());
    assert!(available.contains(&"UpperCase".to_string()));
    assert!(available.contains(&"LowerCase".to_string()));
}

#[test]
fn registry_has_many_transformations() {
    ensure_registry();
    let all_result = list_transformations();
    assert!(all_result.is_ok(), "listing transformations should succeed");
    let Ok(all) = all_result else {
        return;
    };
    assert!(
        all.len() >= 30,
        "Expected at least 30 transforms, got {}",
        all.len()
    );
}

#[test]
fn suggest_column_name_not_empty() {
    let name = TransformationFactory::suggest_column_name("UpperCase", "city");
    assert!(!name.is_empty());
}
