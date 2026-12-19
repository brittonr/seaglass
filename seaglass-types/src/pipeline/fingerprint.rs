//! Content-addressed identities for durable pipeline behavior.
//!
//! This module is pure: callers pass an in-memory `Pipeline`, and the
//! fingerprint code hashes a canonical behavior projection. UI/editor state,
//! timestamps, display metadata, and runtime cache fields are intentionally
//! excluded.

use super::node::Node;
use super::pipeline::Pipeline;
use super::transformation::{OutputMode, Transformation};
use super::validation_item::Validation;
use seaglass_content_identity::{
    fingerprint_canonical_bytes, fingerprint_serializable_value, FingerprintDomain,
    FingerprintMaterialError, BLAKE3_256_ALGORITHM,
};
use serde::Serialize;
use std::collections::BTreeMap;

const CANONICALIZATION_VERSION: &str = "seaglass.pipeline-behavior.v1";

/// A BLAKE3 content fingerprint with canonicalization metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ContentFingerprint {
    /// Canonicalization version used before hashing.
    pub canonicalization: String,
    /// Hash algorithm used for `hex`.
    pub algorithm: String,
    /// Lowercase hex digest.
    pub hex: String,
}

impl ContentFingerprint {
    fn try_for_value<T: Serialize>(value: &T) -> Result<Self, FingerprintMaterialError> {
        let fingerprint =
            fingerprint_serializable_value(FingerprintDomain::PipelineBehavior, value)?;
        Ok(Self {
            canonicalization: CANONICALIZATION_VERSION.to_string(),
            algorithm: BLAKE3_256_ALGORITHM.to_string(),
            hex: fingerprint.digest,
        })
    }

    fn for_value<T: Serialize>(value: &T) -> Self {
        Self::try_for_value(value).unwrap_or_else(|_| {
            let fingerprint = fingerprint_canonical_bytes(FingerprintDomain::PipelineBehavior, &[]);
            Self {
                canonicalization: CANONICALIZATION_VERSION.to_string(),
                algorithm: BLAKE3_256_ALGORITHM.to_string(),
                hex: fingerprint.digest,
            }
        })
    }
}

/// Runtime-facing identity metadata available before pipeline execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PipelineIdentity {
    /// Canonicalization version shared by every contained fingerprint.
    pub canonicalization: String,
    /// Fingerprint of the durable pipeline behavior projection.
    pub pipeline: ContentFingerprint,
    /// Per-node fingerprints in durable pipeline order.
    pub nodes: Vec<NodeFingerprint>,
    /// Per-node validation fingerprints in durable pipeline order.
    pub validations: Vec<ValidationFingerprint>,
    /// Fingerprint of execution options that affect observable behavior.
    pub execution_options: ContentFingerprint,
}

/// Content identity for one pipeline node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NodeFingerprint {
    /// Durable node identifier referenced by downstream inputs.
    pub node_id: String,
    /// Fingerprint of this node's behavior-affecting data.
    pub fingerprint: ContentFingerprint,
}

/// Content identity for one validation rule attached to a node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ValidationFingerprint {
    /// Durable node identifier that owns the rule.
    pub node_id: String,
    /// Validation order within the node.
    pub index: u32,
    /// Fingerprint of validation semantics.
    pub fingerprint: ContentFingerprint,
}

#[derive(Serialize)]
struct CanonicalPipeline<'a> {
    canonicalization: &'static str,
    version: String,
    io: &'a seaglass_kernel::pipeline::IoConfig,
    execution: &'a seaglass_kernel::pipeline::ExecutionConfig,
    validation: &'a seaglass_kernel::pipeline::ValidationConfig,
    nodes: Vec<CanonicalNode<'a>>,
}

#[derive(Serialize)]
struct CanonicalNode<'a> {
    id: &'a str,
    input_source: &'a super::input_source::InputSource,
    join_source: &'a Option<super::input_source::InputSource>,
    transformations: Vec<CanonicalTransformation<'a>>,
    validations: Vec<CanonicalValidation<'a>>,
}

#[derive(Serialize)]
struct CanonicalTransformation<'a> {
    type_name: &'a crate::parsed::TransformationType,
    column: &'a str,
    enabled: bool,
    params: Option<BTreeMap<&'a str, &'a str>>,
    where_clause: &'a Option<String>,
    validate: &'a Option<crate::validation::TransformationValidation>,
    output_mode: &'a OutputMode,
    index: u32,
}

#[derive(Serialize)]
struct CanonicalValidation<'a> {
    expression: &'a Option<String>,
    column: &'a Option<String>,
    severity: &'a Option<String>,
    active: bool,
    where_clause: &'a Option<String>,
    enabled: bool,
    error_message: &'a str,
    mode: &'a crate::validation::ValidationMode,
    index: u32,
    tags: Vec<&'a str>,
}

impl Pipeline {
    /// Return content-addressed identities for durable behavior.
    pub fn identity(&self) -> PipelineIdentity {
        self.try_identity()
            .unwrap_or_else(|_| compatibility_identity(self))
    }

    /// Return content-addressed identities, failing closed on serialization errors.
    pub fn try_identity(&self) -> Result<PipelineIdentity, FingerprintMaterialError> {
        let spec = self.durable_spec();
        let nodes = self
            .pipeline
            .iter()
            .map(|node| {
                Ok(NodeFingerprint {
                    node_id: node.id.to_string(),
                    fingerprint: ContentFingerprint::try_for_value(&canonical_node(node))?,
                })
            })
            .collect::<Result<Vec<_>, FingerprintMaterialError>>()?;
        let validations = self
            .pipeline
            .iter()
            .map(validation_fingerprints)
            .collect::<Result<Vec<_>, FingerprintMaterialError>>()?
            .into_iter()
            .flatten()
            .collect();
        let canonical = CanonicalPipeline {
            canonicalization: CANONICALIZATION_VERSION,
            version: spec.version,
            io: &spec.io,
            execution: &spec.execution,
            validation: &spec.validation,
            nodes: self.pipeline.iter().map(canonical_node).collect(),
        };
        Ok(PipelineIdentity {
            canonicalization: CANONICALIZATION_VERSION.to_string(),
            pipeline: ContentFingerprint::try_for_value(&canonical)?,
            nodes,
            validations,
            execution_options: ContentFingerprint::try_for_value(&canonical.execution)?,
        })
    }
    /// Return the content-addressed identity for one node.
    pub fn node_identity(&self, node_id: &str) -> ContentFingerprint {
        self.pipeline
            .iter()
            .find(|node| node.id == node_id)
            .map(canonical_node)
            .map(|node| ContentFingerprint::for_value(&node))
            .unwrap_or_else(|| ContentFingerprint::for_value(&CanonicalMissingNode { node_id }))
    }
}

#[derive(Serialize)]
struct CanonicalMissingNode<'a> {
    node_id: &'a str,
}

fn compatibility_identity(pipeline: &Pipeline) -> PipelineIdentity {
    let spec = pipeline.durable_spec();
    let nodes = pipeline
        .pipeline
        .iter()
        .map(|node| NodeFingerprint {
            node_id: node.id.to_string(),
            fingerprint: ContentFingerprint::for_value(&canonical_node(node)),
        })
        .collect();
    let validations = pipeline
        .pipeline
        .iter()
        .flat_map(compatibility_validation_fingerprints)
        .collect();
    let canonical = CanonicalPipeline {
        canonicalization: CANONICALIZATION_VERSION,
        version: spec.version,
        io: &spec.io,
        execution: &spec.execution,
        validation: &spec.validation,
        nodes: pipeline.pipeline.iter().map(canonical_node).collect(),
    };
    PipelineIdentity {
        canonicalization: CANONICALIZATION_VERSION.to_string(),
        pipeline: ContentFingerprint::for_value(&canonical),
        nodes,
        validations,
        execution_options: ContentFingerprint::for_value(&canonical.execution),
    }
}

fn validation_fingerprints(
    node: &Node,
) -> Result<Vec<ValidationFingerprint>, FingerprintMaterialError> {
    node.validations
        .iter()
        .map(|validation| {
            Ok(ValidationFingerprint {
                node_id: node.id.to_string(),
                index: validation.index,
                fingerprint: ContentFingerprint::try_for_value(&canonical_validation(validation))?,
            })
        })
        .collect()
}

fn compatibility_validation_fingerprints(node: &Node) -> Vec<ValidationFingerprint> {
    node.validations
        .iter()
        .map(|validation| ValidationFingerprint {
            node_id: node.id.to_string(),
            index: validation.index,
            fingerprint: ContentFingerprint::for_value(&canonical_validation(validation)),
        })
        .collect()
}

fn canonical_node(node: &Node) -> CanonicalNode<'_> {
    CanonicalNode {
        id: &node.id,
        input_source: &node.input_source,
        join_source: &node.join_source,
        transformations: node
            .transformations
            .iter()
            .map(canonical_transformation)
            .collect(),
        validations: node.validations.iter().map(canonical_validation).collect(),
    }
}

fn canonical_transformation(transformation: &Transformation) -> CanonicalTransformation<'_> {
    CanonicalTransformation {
        type_name: &transformation.type_name,
        column: &transformation.column,
        enabled: transformation.enabled,
        params: transformation.params.as_ref().map(|params| {
            params
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str()))
                .collect()
        }),
        where_clause: &transformation.where_clause,
        validate: &transformation.validate,
        output_mode: &transformation.output_mode,
        index: transformation.index,
    }
}

fn canonical_validation(validation: &Validation) -> CanonicalValidation<'_> {
    CanonicalValidation {
        expression: &validation.expression,
        column: &validation.column,
        severity: &validation.severity,
        active: validation.active,
        where_clause: &validation.where_clause,
        enabled: validation.enabled,
        error_message: &validation.error_message,
        mode: &validation.mode,
        index: validation.index,
        tags: validation.tags.iter().map(String::as_str).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::{NodeId, Position, Transformation};

    #[test]
    fn metadata_and_ui_state_do_not_change_pipeline_identity() {
        let base = sample_pipeline();
        let mut edited = sample_pipeline();
        edited.metadata.created_at = "2026-05-18T00:00:00Z".to_string();
        edited.metadata.author = "Operator".to_string();
        edited.pipeline[0].name = "renamed display node".to_string();
        edited.pipeline[0].position = Some(Position { x: 10.0, y: 20.0 });
        edited.selected_node_id = Some("node_1".to_string());
        edited.file_loaded = true;

        assert_eq!(base.identity().pipeline.hex, edited.identity().pipeline.hex);
        assert_eq!(
            base.identity().nodes[0].fingerprint.hex,
            edited.identity().nodes[0].fingerprint.hex
        );
    }

    #[test]
    fn transformation_behavior_changes_pipeline_identity() {
        let base = sample_pipeline();
        let mut changed = sample_pipeline();
        changed.pipeline[0].transformations[0].column = "other_column".to_string();

        assert_ne!(
            base.identity().pipeline.hex,
            changed.identity().pipeline.hex
        );
        assert_ne!(
            base.identity().nodes[0].fingerprint.hex,
            changed.identity().nodes[0].fingerprint.hex
        );
    }

    #[test]
    fn execution_options_have_dedicated_fingerprint() {
        let base = sample_pipeline();
        let mut changed = sample_pipeline();
        changed.execution.parallel = !changed.execution.parallel;

        assert_ne!(
            base.identity().execution_options.hex,
            changed.identity().execution_options.hex
        );
    }

    #[test]
    fn pipeline_identity_uses_domain_separated_blake3_metadata() {
        let identity = sample_pipeline().identity();

        assert_eq!(identity.pipeline.canonicalization, CANONICALIZATION_VERSION);
        assert_eq!(identity.pipeline.algorithm, BLAKE3_256_ALGORITHM);
        assert_eq!(
            identity.nodes[0].fingerprint.algorithm,
            BLAKE3_256_ALGORITHM
        );
    }

    #[test]
    fn fallible_fingerprint_rejects_serialization_failure_without_empty_hash() {
        let mut non_string_keyed = std::collections::BTreeMap::new();
        non_string_keyed.insert(vec!["not", "a", "json", "object", "key"], "value");

        let error = ContentFingerprint::try_for_value(&non_string_keyed)
            .expect_err("non-string JSON map keys should fail closed");

        assert!(matches!(
            error,
            FingerprintMaterialError::Serialization { .. }
        ));
    }

    fn sample_pipeline() -> Pipeline {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new(NodeId::try_from("node_1").expect("valid fixture ID"), "Display name");
        node.transformations
            .push(Transformation::new("uppercase", "customer", "Uppercase customer").with_index(0));
        node.validations.push(
            Validation::new(
                "customer present",
                "customer IS NOT NULL",
                "customer required",
            )
            .with_index(0),
        );
        pipeline.pipeline.push(node);
        pipeline.force_rebuild_index();
        pipeline
    }
}
