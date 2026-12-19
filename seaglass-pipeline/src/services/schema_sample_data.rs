//! Compatibility wrappers for sample data initialization.
//!
//! Canonical sample facts, validation loading, and demo pipeline assembly live
//! in `seaglass_sample_data_provider`. This module keeps the historical
//! pipeline import path and applies execution-engine validation reports.

use seaglass_types::pipeline::Pipeline;

pub use seaglass_sample_data_provider::{
    build_sample_validations, true_e2e_demo_story_facts, TrueE2eDemoStoryFacts,
    TrueE2eDemoStoryHighlight, TrueE2eDemoValidationCallout,
    TRUE_E2E_DEMO_EXPECTED_VALIDATION_ISSUES, TRUE_E2E_DEMO_ROW_COUNT, TRUE_E2E_DEMO_TITLE,
};

/// Result of sample data initialization.
#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SampleDataInitResult {
    pub validation_errors: u32,
    pub validation_warnings: u32,
    pub validation_failed: Option<String>,
    pub sample_data_failed: bool,
}

/// Create a new pipeline with sample data, returning results as data.
#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
pub fn create_with_sample_data() -> (Pipeline, SampleDataInitResult) {
    let (mut pipeline, owner_result) = seaglass_sample_data_provider::create_sample_pipeline();
    let mut result = SampleDataInitResult {
        sample_data_failed: owner_result.sample_data_failed,
        ..SampleDataInitResult::default()
    };

    if !result.sample_data_failed {
        apply_sample_pipeline_validation(&mut pipeline, &mut result);
    }

    (pipeline, result)
}

/// Create a new pipeline with sample data for demos.
#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
pub fn with_sample_data() -> Pipeline {
    let (pipeline, result) = create_with_sample_data();

    if result.sample_data_failed {
        return pipeline;
    }

    tracing::info!("Applying validations to sample data node");

    if let Some(error) = &result.validation_failed {
        tracing::error!("Failed to apply initial validations: {}", error);
    } else {
        tracing::info!(
            "Initial validation found {} errors, {} warnings",
            result.validation_errors,
            result.validation_warnings
        );
    }

    pipeline
}

/// Create the canonical local true E2E demo pipeline for browser demo bootstrap.
#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
pub fn with_true_e2e_demo_data() -> Pipeline {
    let (pipeline, result) = seaglass_sample_data_provider::create_true_e2e_demo_pipeline();
    if result.sample_data_failed {
        tracing::error!("Failed to construct true E2E demo pipeline facts");
    }
    pipeline
}

#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
fn apply_sample_pipeline_validation(pipeline: &mut Pipeline, result: &mut SampleDataInitResult) {
    if let Some(node) = pipeline.pipeline.first_mut() {
        apply_sample_node_validation(node, result);
    }
}

#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
fn apply_sample_node_validation(
    node: &mut seaglass_types::pipeline::Node,
    result: &mut SampleDataInitResult,
) {
    debug_assert!(!node.name.trim().is_empty());
    let Some(input_data) = node.input_df.as_ref() else {
        return;
    };

    match crate::executor::validation::apply_node_validation(
        input_data,
        &node.validations,
        crate::executor::validation::NodeValidationContext {
            node_id: &node.id,
            node_name: &node.name,
        },
    ) {
        Ok((_, validation_report)) => {
            let counts = validation_report.issue_counts();
            result.validation_errors = validation_count_to_u32(counts.errors);
            result.validation_warnings = validation_count_to_u32(counts.warnings);
            node.validation_report = Some(validation_report);
        }
        Err(err) => {
            result.validation_failed = Some(err.to_string());
        }
    }
}

#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
fn validation_count_to_u32(count: usize) -> u32 {
    match u32::try_from(count) {
        Ok(value) => value,
        Err(_) => u32::MAX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_SAMPLE_NODE_COUNT: usize = 1;
    const EXPECTED_TRUE_DEMO_NODE_COUNT: usize = 2;

    #[test]
    fn build_sample_validations_delegates_to_sample_provider() {
        let compat_validations = build_sample_validations();
        let owner_validations = seaglass_sample_data_provider::build_sample_validations();

        assert_eq!(compat_validations.len(), owner_validations.len());
        assert_eq!(compat_validations.first(), owner_validations.first());
    }

    #[test]
    fn create_with_sample_data_applies_engine_validation_when_possible() {
        let (pipeline, result) = create_with_sample_data();

        assert!(!result.sample_data_failed);
        assert_eq!(pipeline.pipeline.len(), EXPECTED_SAMPLE_NODE_COUNT);
        let node = pipeline
            .pipeline
            .first()
            .expect("sample pipeline should contain a node");
        assert!(node.validation_report.is_some() || result.validation_failed.is_some());
    }

    #[test]
    fn true_e2e_demo_data_is_runtime_ready() {
        let pipeline = with_true_e2e_demo_data();

        assert!(pipeline.file_loaded);
        assert_eq!(pipeline.pipeline.len(), EXPECTED_TRUE_DEMO_NODE_COUNT);
        assert!(pipeline
            .metadata
            .description
            .contains(seaglass_sample_data_provider::TRUE_E2E_DEMO_TITLE));
    }

    #[test]
    fn validation_wrapper_skips_nodes_without_input_data() {
        let mut node = seaglass_types::pipeline::Node::new(
            "sample".try_into().expect("valid fixture ID"),
            "Sample",
        );
        let mut result = SampleDataInitResult::default();

        apply_sample_node_validation(&mut node, &mut result);

        assert!(node.validation_report.is_none());
        assert!(result.validation_failed.is_none());
        assert_eq!(result.validation_errors, u32::default());
        assert_eq!(result.validation_warnings, u32::default());
    }
}
