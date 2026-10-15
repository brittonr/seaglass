//! Imperative shell: evaluate user-edited Nickel source into a Pipeline.
//!
//! This adapter owns web string-evaluation error formatting and delegates the
//! evaluator call to the Seaglass config Nickel owner crate.

use seaglass_types::pipeline::Pipeline;
use thiserror::Error;

/// String-evaluation request for user-edited Nickel pipeline source.
pub struct NickelPipelineSourceRequest<'a> {
    pub source: &'a str,
}

/// Error from applying user-edited Nickel source.
#[derive(Debug, Error)]
pub enum NickelEditError {
    /// Nickel evaluation or contract failure.
    #[error("{message}")]
    Evaluation { message: String },
}

/// Evaluate a user-edited Nickel pipeline string into a Pipeline.
///
/// Returns the deserialized Pipeline on success, or a formatted error message.
pub fn evaluate_pipeline_source(
    request: NickelPipelineSourceRequest<'_>,
) -> Result<Pipeline, NickelEditError> {
    seaglass_config_nickel::evaluate_pipeline_str::<Pipeline>(request.source).map_err(|error| {
        NickelEditError::Evaluation {
            message: error.to_string(),
        }
    })
}

/// Compatibility wrapper for existing web callers.
pub fn apply_nickel_source(source: &str) -> Result<Pipeline, NickelEditError> {
    evaluate_pipeline_source(NickelPipelineSourceRequest { source })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MALFORMED_NICKEL: &str = "let x = in";
    const MISSING_IMPORT_NICKEL: &str = r#"import "missing.ncl""#;

    #[test]
    fn evaluate_pipeline_source_reports_malformed_source() {
        let error = evaluate_pipeline_source(NickelPipelineSourceRequest {
            source: MALFORMED_NICKEL,
        })
        .expect_err("malformed Nickel should fail");

        match error {
            NickelEditError::Evaluation { message } => {
                assert!(!message.is_empty());
            }
        }
    }

    #[test]
    fn evaluate_pipeline_source_reports_missing_import() {
        let error = evaluate_pipeline_source(NickelPipelineSourceRequest {
            source: MISSING_IMPORT_NICKEL,
        })
        .expect_err("missing import should fail");

        match error {
            NickelEditError::Evaluation { message } => {
                assert!(message.contains("missing.ncl"));
            }
        }
    }
}
