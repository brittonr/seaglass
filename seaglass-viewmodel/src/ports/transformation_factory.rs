//! Transformation creation port for viewmodel shell logic.

use crate::transformation_shell::{TransformationCreateRequest, TransformationShellError};
use seaglass_types::pipeline::Transformation;

/// Narrow port for creating transformations from an adapter-owned backend.
pub trait TransformationFactoryPort {
    type Error: std::fmt::Display;

    fn create_transformation(
        &self,
        request: TransformationCreateRequest<'_>,
    ) -> Result<Transformation, Self::Error>;
}

/// Adapter return type after shell error mapping.
pub type TransformationFactoryPortResult = Result<Transformation, TransformationShellError>;
