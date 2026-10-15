//! Compatibility facade for Polars-backed conditional transformations.

pub use seaglass_transform_polars::implementations::conditional_ops::{
    ConditionalCastTransformation, ConditionalNullTransformation, ConditionalReplaceTransformation,
    ConditionalTransformTransformation,
};

/// Register all conditional transformations.
pub fn register_conditional_transformations() -> Result<(), crate::registry::RegistryError> {
    use crate::registry::register_transformation;

    for (name, transformation) in
        seaglass_transform_polars::implementations::conditional_ops::conditional_transformations()
    {
        register_transformation(name, transformation)?;
    }

    Ok(())
}
