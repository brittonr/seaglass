//! ValidatedPipeline — a pipeline that has passed structural validation.
//!
//! Can only be constructed through `parse_pipeline()`. The type carries
//! proof that the pipeline is structurally valid: version is valid,
//! IO config has valid formats, no duplicate node IDs, no cycles, etc.
//!
//! Downstream code that needs a valid pipeline accepts `&ValidatedPipeline`
//! instead of `&Pipeline`, making invalid pipelines unrepresentable in
//! function signatures.

use crate::schema::Pipeline;
use crate::validation::error::PipelineValidationError;
use crate::validation::pipeline::validate_pipeline;

/// A pipeline that has passed structural validation.
///
/// Can only be constructed through `parse_pipeline()`.
///
/// The wrapper intentionally does not implement `Deref<Target = Pipeline>`;
/// callers must choose `inner()`, `as_ref()`, or `into_inner()` explicitly.
///
/// ```
/// use seaglass_pipeline::Pipeline;
/// use seaglass_pipeline::validated_pipeline::parse_pipeline;
///
/// let validated = parse_pipeline(Pipeline::new()).expect("empty pipeline should validate");
/// assert_eq!(validated.inner().pipeline.len(), 0);
/// assert_eq!(validated.as_ref().pipeline.len(), 0);
/// ```
///
/// ```compile_fail
/// use seaglass_pipeline::Pipeline;
/// use seaglass_pipeline::validated_pipeline::parse_pipeline;
///
/// let validated = parse_pipeline(Pipeline::new()).expect("empty pipeline should validate");
/// let _implicit_field_access = validated.pipeline.len();
/// ```
///
/// ```compile_fail
/// use seaglass_pipeline::Pipeline;
/// use seaglass_pipeline::validated_pipeline::{ValidatedPipeline, parse_pipeline};
///
/// fn takes_pipeline(pipeline: &Pipeline) -> usize {
///     pipeline.pipeline.len()
/// }
///
/// let validated: ValidatedPipeline = parse_pipeline(Pipeline::new())
///     .expect("empty pipeline should validate");
/// let _implicit_reference_coercion = takes_pipeline(&validated);
/// ```
///
/// Guarantees:
/// - Version is a valid SemVer
/// - IO config has valid file formats
/// - All node IDs are unique
/// - All node references resolve to existing nodes
/// - No cycles in the DAG
/// - All transformation configs pass validate_config()
#[derive(Debug)]
pub struct ValidatedPipeline {
    inner: Pipeline,
}

impl ValidatedPipeline {
    /// Access the underlying pipeline.
    pub fn inner(&self) -> &Pipeline {
        &self.inner
    }

    /// Unwrap into the raw Pipeline (e.g., for serialization or mutation).
    /// After mutation, must re-parse to get a ValidatedPipeline.
    pub fn into_inner(self) -> Pipeline {
        self.inner
    }
}

impl AsRef<Pipeline> for ValidatedPipeline {
    fn as_ref(&self) -> &Pipeline {
        &self.inner
    }
}

/// Parse a raw Pipeline into a ValidatedPipeline.
///
/// Performs all structural checks and returns the proof as a type.
/// This is the only way to construct a ValidatedPipeline.
pub fn parse_pipeline(pipeline: Pipeline) -> Result<ValidatedPipeline, PipelineValidationError> {
    validate_pipeline(&pipeline)?;
    Ok(ValidatedPipeline { inner: pipeline })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsed_pipeline_exposes_only_explicit_accessors() {
        let pipeline = Pipeline::new();
        let validated = parse_pipeline(pipeline).expect("empty pipeline should validate");

        assert_eq!(validated.inner().pipeline.len(), 0);
        assert_eq!(validated.as_ref().pipeline.len(), 0);
    }

    #[test]
    fn into_inner_returns_the_validated_pipeline() {
        let pipeline = Pipeline::new();
        let validated = parse_pipeline(pipeline).expect("empty pipeline should validate");
        let returned = validated.into_inner();

        assert_eq!(returned.pipeline.len(), 0);
        assert_eq!(returned.version.to_string(), "0.1.0");
    }
}
