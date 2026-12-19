//! Transformation registry compatibility facade.
//!
//! Metadata and parameter schema types live in `seaglass-registry-model`;
//! transformation execution traits remain here while downstream crates migrate.

pub use seaglass_registry_model::*;

use crate::errors::SchemaError;
use polars::prelude::Expr;
use std::collections::HashMap;
use std::sync::Arc;

/// Core trait that all transformations must implement.
pub trait TransformationDefinition: Send + Sync {
    fn metadata(&self) -> TransformationMetadata;
    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError>;

    /// Parse and validate parameters, returning typed values.
    ///
    /// Default implementation uses `parse_params_from_metadata` with the
    /// transformation's parameter definitions from `metadata()`.
    /// Transformations with complex inter-parameter constraints should
    /// override this method.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility trait must preserve metadata-driven parsing for existing implementors"
        )
    )]
    fn parse_params(
        &self,
        params: &HashMap<std::string::String, std::string::String>,
    ) -> Result<crate::parsed::ParsedParams, crate::errors::ParamValidationError> {
        crate::parsed::parse_params_from_metadata(params, &self.metadata().parameters)
    }

    /// Validate parameters without returning typed values.
    ///
    /// Default implementation delegates to `parse_params` and discards the result.
    /// Override `parse_params` instead of this method for custom validation logic.
    /// The CLI and runner never call this (the factory, wasm registry, and conditional inner
    /// params do), so enforce data-protecting bounds in `execute` as well.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility trait must preserve parse-based validation for existing implementors"
        )
    )]
    fn validate_params(
        &self,
        params: &HashMap<std::string::String, std::string::String>,
    ) -> Result<(), crate::errors::ParamValidationError> {
        self.parse_params(params).map(|_| ())
    }
}

/// Compatibility alias for older call sites during migration.
pub use TransformationDefinition as TransformationRegistry;

/// Type alias for boxed transformation definitions.
pub type BoxedTransformation = Box<dyn TransformationDefinition>;

/// Type alias for arc-wrapped transformation definitions.
pub type ArcTransformation = Arc<dyn TransformationDefinition>;
