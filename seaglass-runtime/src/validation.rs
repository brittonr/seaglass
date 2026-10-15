//! Pipeline file-validation shell for product callers.

use seaglass_types::pipeline::Pipeline;

const EMPTY_PIPELINE_PATH_ERROR: &str = "pipeline path cannot be empty";

/// Runtime-owned failure returned while loading and validating a pipeline file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineValidationError {
    reason: String,
}

impl PipelineValidationError {
    fn new(reason: impl Into<String>) -> Self {
        let reason = reason.into();
        debug_assert!(!reason.is_empty());
        Self { reason }
    }

    /// Stable diagnostic text from the validation backend.
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl std::fmt::Display for PipelineValidationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for PipelineValidationError {}

/// Load and validate one Nickel pipeline through the runtime shell.
// r[impl testing.architecture-dependency-enforcement-completion.scenario.selected-budgets]
pub fn load_and_validate_pipeline(path: &str) -> Result<Pipeline, PipelineValidationError> {
    load_and_validate_with(path, seaglass_pipeline::validation::load_and_validate)
}

fn load_and_validate_with<E>(
    path: &str,
    loader: impl FnOnce(&str) -> Result<Pipeline, E>,
) -> Result<Pipeline, PipelineValidationError>
where
    E: std::fmt::Display,
{
    if path.trim().is_empty() {
        return Err(PipelineValidationError::new(EMPTY_PIPELINE_PATH_ERROR));
    }

    loader(path).map_err(|error| PipelineValidationError::new(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_PIPELINE_PATH: &str = "pipeline.ncl";
    const BACKEND_FAILURE: &str = "backend validation failed";
    const EXPECTED_DESCRIPTION: &str = "runtime validation fixture";
    const EMPTY_PIPELINE_PATH: &str = "";

    #[derive(Debug)]
    struct FixtureError;

    impl std::fmt::Display for FixtureError {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str(BACKEND_FAILURE)
        }
    }

    #[test]
    fn valid_pipeline_loader_result_passes_through() {
        let mut expected = Pipeline::new();
        expected.metadata.description = EXPECTED_DESCRIPTION.to_string();
        let result = load_and_validate_with(VALID_PIPELINE_PATH, |_| {
            Ok::<Pipeline, FixtureError>(expected)
        });

        let pipeline = result.expect("valid loader result must pass through");
        assert_eq!(pipeline.metadata.description, EXPECTED_DESCRIPTION);
        assert!(pipeline.pipeline.is_empty());
    }

    #[test]
    fn backend_failure_keeps_its_diagnostic_text() {
        let result = load_and_validate_with(VALID_PIPELINE_PATH, |_| {
            Err::<Pipeline, FixtureError>(FixtureError)
        });

        assert_eq!(result, Err(PipelineValidationError::new(BACKEND_FAILURE)));
    }

    #[test]
    fn empty_path_fails_before_backend_work() {
        let result =
            load_and_validate_with(EMPTY_PIPELINE_PATH, |_| -> Result<Pipeline, FixtureError> {
                panic!("empty path must not reach the backend loader")
            });

        assert_eq!(
            result,
            Err(PipelineValidationError::new(EMPTY_PIPELINE_PATH_ERROR))
        );
    }
}
