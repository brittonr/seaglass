//! Compatibility facade for Polars-backed type transformations.

pub use seaglass_transform_polars::implementations::type_ops::{
    ToBooleanTransformation, ToFloatTransformation, ToIntTransformation, ToStringTransformation,
};

/// Register all type transformations.
pub fn register_type_transformations() -> Result<(), crate::registry::RegistryError> {
    use crate::registry::register_transformation;

    for (name, transformation) in
        seaglass_transform_polars::implementations::type_ops::type_transformations()
    {
        register_transformation(name, transformation)?;
    }

    Ok(())
}
