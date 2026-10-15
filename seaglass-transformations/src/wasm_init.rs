//! Built-in transformation names, iterated from the enum's authoritative inventory.
//! Executor-managed and externally registered types have separate owners.

use seaglass_types::parsed::TransformationType;

/// Enumerate shared built-in names without an allocated duplicate catalog.
pub fn builtin_transformation_names() -> impl Iterator<Item = &'static str> {
    TransformationType::BUILTINS
        .iter()
        .filter(|kind| !kind.is_executor_managed() && !kind.is_external())
        .map(TransformationType::as_str)
}

#[cfg(test)]
mod tests {
    use super::builtin_transformation_names;
    use crate::wasm_registry::WasmTransformationRegistry;

    #[test]
    fn builtin_name_iterator_matches_wasm_registry_defaults() {
        let mut builtin_names: Vec<String> = builtin_transformation_names()
            .map(str::to_string)
            .collect();
        builtin_names.sort();

        let registry_names: Vec<String> = WasmTransformationRegistry::with_defaults()
            .list()
            .into_iter()
            .map(|metadata| metadata.name)
            .collect();

        assert_eq!(builtin_names, registry_names);
    }
}
