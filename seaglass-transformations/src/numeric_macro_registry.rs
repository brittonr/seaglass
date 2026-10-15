//! Compatibility facade for macro-based numeric transformations.

pub use seaglass_transform_polars::numeric_macro_registry::{
    get_all_numeric_transformations, numeric_macro_transformations, AbsTransformation,
    AddTransformation, CeilTransformation, DivideTransformation, FloorTransformation,
    LogTransformation, ModTransformation, MultiplyTransformation, PowerTransformation,
    RoundTransformation, SqrtTransformation, SubtractTransformation,
};

/// Functional core: register all macro-based numeric transformations.
/// Returns a list of (name, error) pairs for any registrations that failed.
pub fn register_numeric_macro_transformations() -> Vec<(String, crate::registry::RegistryError)> {
    use crate::registry::register_transformation;

    let transformations = numeric_macro_transformations();
    let transformation_count = transformations.len();
    let mut failures = Vec::with_capacity(transformation_count);

    for (name, transformation) in transformations {
        if let Err(error) = register_transformation(name, transformation) {
            failures.push((name.to_string(), error));
        }
    }

    failures
}
