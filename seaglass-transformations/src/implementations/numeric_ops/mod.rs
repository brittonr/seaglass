//! Compatibility facade for Polars-backed numeric transformations.

pub mod advanced;
pub mod arithmetic;
pub mod basic;
pub mod common;

pub use seaglass_transform_polars::numeric_owner::{
    AbsTransformation, AddTransformation, CeilTransformation, DivideTransformation,
    FloorTransformation, LogTransformation, ModTransformation, MultiplyTransformation,
    PowerTransformation, RoundTransformation, SqrtTransformation, SubtractTransformation,
};

/// Register all numeric transformations.
pub fn register_numeric_transformations() -> Result<(), crate::registry::RegistryError> {
    use crate::registry::register_transformation;

    for (name, transformation) in
        seaglass_transform_polars::numeric_owner::numeric_transformations()
    {
        register_transformation(name, transformation)?;
    }

    Ok(())
}
