//! Compatibility facade for Polars-backed regex transformations.

pub use seaglass_transform_polars::implementations::regex_ops::{
    RegexExtractTransformation, RegexReplaceTransformation, RegexValidateTransformation,
};

/// Register all regex transformations.
pub fn register_regex_transformations() -> Result<(), crate::registry::RegistryError> {
    use crate::registry::register_transformation;

    for (name, transformation) in
        seaglass_transform_polars::implementations::regex_ops::regex_transformations()
    {
        register_transformation(name, transformation)?;
    }

    Ok(())
}
