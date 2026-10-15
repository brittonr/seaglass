//! Compatibility facade for Polars-backed string transformations.

pub mod advanced;
pub mod analysis;
pub mod basic;
pub mod common;
pub mod manipulation;

pub use seaglass_transform_polars::implementations::string_ops::{
    CapitalizeTransformation, ConcatenateTransformation, ContainsTransformation,
    EndsWithTransformation, LengthTransformation, LowerCaseTransformation,
    NormalizeWhitespaceTransformation, PadLeftTransformation, PadRightTransformation,
    RemoveNonAlphanumericTransformation, ReplaceTransformation, SplitTransformation,
    StartsWithTransformation, SubstringTransformation, TrimTransformation,
    UpperCaseTransformation,
};

/// Initialize and register all string transformations.
pub fn register_string_transformations() -> Result<(), crate::registry::RegistryError> {
    use crate::registry::register_transformation;

    for (name, transformation) in
        seaglass_transform_polars::implementations::string_ops::string_transformations()
    {
        register_transformation(name, transformation)?;
    }

    Ok(())
}
