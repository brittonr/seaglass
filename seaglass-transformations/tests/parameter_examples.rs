use seaglass_transformations::init;
use seaglass_transformations::registry::list_transformations;
use std::sync::Once;
static INIT: Once = Once::new();
fn ensure_registry() { INIT.call_once(|| { init::init_builtin_transformations(); }); }

// Metadata examples are what the transformation picker prefills and what the guide's
// parameter tables mirror, so an example that names an undeclared parameter (which the
// contract refuses) or omits a required one (which Add refuses) is a broken example.

#[test]
fn examples_name_only_declared_parameters() {
    ensure_registry();
    let metadata = list_transformations().expect("registry lists");
    let mut unknown = Vec::new();
    let mut missing = Vec::new();
    for meta in &metadata {
        for (index, example) in meta.examples.iter().enumerate() {
            for key in example.params.keys() {
                if !meta.parameters.iter().any(|p| p.name == *key) {
                    unknown.push(format!("{}[{}]: unknown example param '{key}'", meta.name, index));
                }
            }
            for p in &meta.parameters {
                if p.required && !example.params.contains_key(&p.name) {
                    missing.push(format!("{}[{}]: example omits required '{}'", meta.name, index, p.name));
                }
            }
        }
    }
    assert!(unknown.is_empty(), "example parameters the contract refuses:\n{}", unknown.join("\n"));
    assert!(
        missing.is_empty(),
        "examples that omit a required parameter:\n{}",
        missing.join("\n")
    );
}
