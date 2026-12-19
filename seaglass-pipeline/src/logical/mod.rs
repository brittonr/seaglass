//! Backend-neutral logical execution plan.
//!
//! This module is a pure Seaglass-owned semantic layer between pipeline model
//! types and backend-specific lowering. It does not import compute backend
//! expression or frame types.

use crate::transformation_semantics::{
    BuiltinTransformationSemantics, LogicalSemanticKind, TransformationSemantics,
};
use crate::{InputSource, OutputMode, Pipeline, Transformation, Validation};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

const LOGICAL_FEATURE_COUNT: usize = 6;

/// Backend-neutral logical plan for one pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalPlan {
    /// Logical nodes in durable pipeline order.
    pub nodes: Vec<LogicalNode>,
}

/// Backend-neutral logical node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalNode {
    /// Node id.
    pub id: seaglass_kernel::pipeline::NodeId,
    /// Primary input source.
    pub input: LogicalInput,
    /// Optional join input source.
    pub join_input: Option<LogicalInput>,
    /// Operations derived from enabled transformations.
    pub operations: Vec<LogicalOperation>,
    /// Validation fragments attached to this node.
    pub validations: Vec<LogicalValidation>,
}

/// Backend-neutral input reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogicalInput {
    /// Original in-memory or file input.
    Original,
    /// File input selected by pipeline I/O config.
    File,
    /// Output of another node.
    Node(seaglass_kernel::pipeline::NodeId),
    /// Unmatched branch of a conditional split.
    NodeUnmatched(seaglass_kernel::pipeline::NodeId),
}

/// Backend-neutral logical operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogicalOperation {
    /// Generic expression-like transformation.
    Expression(LogicalExpressionTransform),
    /// Row filter operation.
    Filter(LogicalPredicate),
    /// Aggregate operation.
    Aggregate(LogicalAggregate),
    /// Join operation.
    Join(LogicalJoin),
    /// Sort operation.
    Sort(LogicalSort),
}

/// Expression-like transformation with Seaglass-owned fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalExpressionTransform {
    /// Transformation name.
    pub transform: String,
    /// Target column.
    pub column: String,
    /// Output mode.
    pub output_mode: LogicalOutputMode,
    /// Backend-neutral string parameters.
    pub params: BTreeMap<String, String>,
    /// Optional condition.
    pub where_clause: Option<String>,
}

/// Backend-neutral predicate representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalPredicate {
    /// Predicate expression text owned by Seaglass.
    pub expression: String,
}

/// Backend-neutral aggregate operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalAggregate {
    /// Aggregate expression or function name.
    pub expression: String,
    /// Parameters used by aggregate lowering.
    pub params: BTreeMap<String, String>,
}

/// Backend-neutral join operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalJoin {
    /// Secondary input source for the join.
    pub source: Option<LogicalInput>,
    /// Parameters used by join lowering.
    pub params: BTreeMap<String, String>,
}

/// Backend-neutral sort operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalSort {
    /// Parameters used by sort lowering.
    pub params: BTreeMap<String, String>,
}

/// Backend-neutral validation plan fragment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalValidation {
    /// Validation name.
    pub name: String,
    /// Validation predicate, if present.
    pub predicate: Option<LogicalPredicate>,
    /// Whether validation is enabled.
    pub enabled: bool,
}

/// Backend-neutral output mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogicalOutputMode {
    /// Replace target column.
    Replace,
    /// Create default derived column.
    NewColumn,
    /// Create named derived column.
    CustomColumn(String),
}

/// Feature families a backend must explicitly support.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogicalFeature {
    /// Expression transformation lowering.
    Expression,
    /// Filter lowering.
    Filter,
    /// Aggregate lowering.
    Aggregate,
    /// Join lowering.
    Join,
    /// Sort lowering.
    Sort,
    /// Validation lowering.
    Validation,
}

/// Backend capability set checked before execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendCapabilities {
    /// Stable backend name.
    pub backend: &'static str,
    supported_features: BTreeSet<LogicalFeature>,
}

/// Logical planning error.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LogicalPlanError {
    /// Backend cannot lower an operation present in the logical plan.
    #[error("backend '{backend}' does not support logical feature {feature:?}")]
    UnsupportedBackendCapability {
        /// Backend name.
        backend: &'static str,
        /// Missing feature.
        feature: LogicalFeature,
    },
}

impl LogicalPlan {
    /// Build a backend-neutral logical plan from built-in pipeline semantics.
    pub fn from_pipeline(pipeline: &Pipeline) -> Self {
        Self::from_pipeline_with_semantics(pipeline, &BuiltinTransformationSemantics::new())
    }

    /// Build a backend-neutral logical plan from an explicit semantics provider.
    pub fn from_pipeline_with_semantics<S>(pipeline: &Pipeline, semantics: &S) -> Self
    where
        S: TransformationSemantics,
    {
        let nodes = pipeline
            .pipeline
            .iter()
            .map(|node| logical_node_from_node_with_semantics(node, semantics))
            .collect();
        Self { nodes }
    }

    /// Return all feature families used by this plan.
    pub fn required_features(&self) -> BTreeSet<LogicalFeature> {
        let mut features = BTreeSet::new();
        for node in &self.nodes {
            record_node_features(node, &mut features);
        }
        features
    }
}

impl BackendCapabilities {
    /// Build a capability set for a backend.
    pub fn new<I>(backend: &'static str, supported_features: I) -> Self
    where
        I: IntoIterator<Item = LogicalFeature>,
    {
        Self {
            backend,
            supported_features: supported_features.into_iter().collect(),
        }
    }

    /// Check whether one feature is supported.
    pub fn supports(&self, feature: LogicalFeature) -> bool {
        self.supported_features.contains(&feature)
    }

    /// Assert support for all features required by a plan.
    pub fn require_plan(&self, plan: &LogicalPlan) -> Result<(), LogicalPlanError> {
        for feature in plan.required_features() {
            if !self.supports(feature) {
                return Err(LogicalPlanError::UnsupportedBackendCapability {
                    backend: self.backend,
                    feature,
                });
            }
        }
        Ok(())
    }
}

fn logical_node_from_node_with_semantics<S>(node: &crate::Node, semantics: &S) -> LogicalNode
where
    S: TransformationSemantics,
{
    debug_assert_ne!(
        node.name.trim().len(),
        0,
        "logical node name cannot be empty"
    );
    let operations = node
        .transformations
        .iter()
        .filter(|transformation| transformation.enabled)
        .map(|transformation| {
            logical_operation_from_transformation_with_semantics(transformation, node, semantics)
        })
        .collect();
    let validations = node
        .validations
        .iter()
        .map(logical_validation_from_item)
        .collect();

    LogicalNode {
        id: node.id.clone(),
        input: logical_input_from_source(&node.input_source),
        join_input: node
            .join_source
            .as_ref()
            .filter(|_| node.has_enabled_join())
            .map(logical_input_from_source),
        operations,
        validations,
    }
}

fn logical_input_from_source(source: &InputSource) -> LogicalInput {
    match source {
        InputSource::Original => LogicalInput::Original,
        InputSource::File => LogicalInput::File,
        InputSource::Node(node_id) => LogicalInput::Node(node_id.clone()),
        InputSource::NodeUnmatched(node_id) => LogicalInput::NodeUnmatched(node_id.clone()),
    }
}

fn logical_operation_from_transformation_with_semantics<S>(
    transformation: &Transformation,
    node: &crate::schema::Node,
    semantics: &S,
) -> LogicalOperation
where
    S: TransformationSemantics,
{
    debug_assert!(
        transformation.enabled,
        "disabled transformations are filtered first"
    );
    let params = sorted_params(transformation);
    match semantics.logical_kind(&transformation.type_name) {
        LogicalSemanticKind::Filter => LogicalOperation::Filter(LogicalPredicate {
            expression: predicate_text(transformation),
        }),
        LogicalSemanticKind::Aggregate => LogicalOperation::Aggregate(LogicalAggregate {
            expression: transformation.type_name.as_str().to_string(),
            params,
        }),
        LogicalSemanticKind::Join => LogicalOperation::Join(LogicalJoin {
            source: node.join_source.as_ref().map(logical_input_from_source),
            params,
        }),
        LogicalSemanticKind::Sort => LogicalOperation::Sort(LogicalSort { params }),
        LogicalSemanticKind::Expression => {
            LogicalOperation::Expression(LogicalExpressionTransform {
                transform: transformation.type_name.as_str().to_string(),
                column: transformation.column.clone(),
                output_mode: logical_output_mode(&transformation.output_mode),
                params,
                where_clause: transformation.where_clause.clone(),
            })
        }
    }
}

fn predicate_text(transformation: &Transformation) -> String {
    transformation
        .where_clause
        .clone()
        .or_else(|| transformation.get_param("where_clause").cloned())
        .or_else(|| transformation.get_param("condition").cloned())
        .or_else(|| transformation.get_param("filter").cloned())
        .unwrap_or_default()
}

fn logical_output_mode(output_mode: &OutputMode) -> LogicalOutputMode {
    match output_mode {
        OutputMode::Replace => LogicalOutputMode::Replace,
        OutputMode::NewColumn => LogicalOutputMode::NewColumn,
        OutputMode::CustomColumn(name) => LogicalOutputMode::CustomColumn(name.clone()),
    }
}

fn logical_validation_from_item(validation: &Validation) -> LogicalValidation {
    LogicalValidation {
        name: validation.name.clone(),
        predicate: validation
            .expression
            .clone()
            .map(|expression| LogicalPredicate { expression }),
        enabled: validation.enabled,
    }
}

fn sorted_params(transformation: &Transformation) -> BTreeMap<String, String> {
    transformation
        .params
        .clone()
        .unwrap_or_default()
        .into_iter()
        .collect()
}

fn record_node_features(node: &LogicalNode, features: &mut BTreeSet<LogicalFeature>) {
    debug_assert!(features.len() <= LOGICAL_FEATURE_COUNT);
    for operation in &node.operations {
        match operation {
            LogicalOperation::Expression(_) => {
                features.insert(LogicalFeature::Expression);
            }
            LogicalOperation::Filter(_) => {
                features.insert(LogicalFeature::Filter);
            }
            LogicalOperation::Aggregate(_) => {
                features.insert(LogicalFeature::Aggregate);
            }
            LogicalOperation::Join(_) => {
                features.insert(LogicalFeature::Join);
            }
            LogicalOperation::Sort(_) => {
                features.insert(LogicalFeature::Sort);
            }
        }
    }

    if node.validations.iter().any(|validation| validation.enabled) {
        features.insert(LogicalFeature::Validation);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, Transformation, Validation};
    use seaglass_types::parsed::TransformationType;
    use std::collections::HashMap;

    #[test]
    fn logical_plan_records_supported_operation_features() {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new("node_1".try_into().expect("valid fixture ID"), "Node 1");
        node.transformations.push(Transformation {
            type_name: TransformationType::Filter,
            enabled: true,
            where_clause: Some("amount > 10".to_string()),
            ..Default::default()
        });
        node.transformations.push(Transformation {
            type_name: TransformationType::Sort,
            enabled: true,
            ..Default::default()
        });
        node.validations.push(Validation {
            name: "amount_present".to_string(),
            expression: Some("amount IS NOT NULL".to_string()),
            enabled: true,
            ..Default::default()
        });
        pipeline.pipeline.push(node);

        let plan = LogicalPlan::from_pipeline(&pipeline);
        let features = plan.required_features();

        assert!(features.contains(&LogicalFeature::Filter));
        assert!(features.contains(&LogicalFeature::Sort));
        assert!(features.contains(&LogicalFeature::Validation));
    }

    #[test]
    fn predicate_text_reads_where_clause_param() {
        let transformation = Transformation {
            type_name: TransformationType::Filter,
            params: Some(HashMap::from([(
                "where_clause".to_string(),
                "amount > 0".to_string(),
            )])),
            ..Default::default()
        };

        assert_eq!(predicate_text(&transformation), "amount > 0");
    }

    #[test]
    fn predicate_text_is_empty_without_filter_inputs() {
        let transformation = Transformation {
            type_name: TransformationType::Filter,
            ..Default::default()
        };

        assert_eq!(predicate_text(&transformation).len(), 0);
    }

    #[test]
    fn backend_capability_check_rejects_unsupported_feature() {
        let mut pipeline = Pipeline::new();
        assert_eq!(pipeline.pipeline.len(), 0);
        assert!(!BackendCapabilities::new("empty", std::iter::empty())
            .supports(LogicalFeature::Expression));
        let mut node = Node::new("node_1".try_into().expect("valid fixture ID"), "Node 1");
        node.transformations.push(Transformation {
            type_name: TransformationType::Join,
            enabled: true,
            ..Default::default()
        });
        pipeline.pipeline.push(node);
        let plan = LogicalPlan::from_pipeline(&pipeline);
        let capabilities = BackendCapabilities::new("limited", [LogicalFeature::Expression]);

        let error = capabilities.require_plan(&plan).unwrap_err();

        assert!(matches!(
            error,
            LogicalPlanError::UnsupportedBackendCapability {
                backend: "limited",
                feature: LogicalFeature::Join,
            }
        ));
    }

    #[test]
    fn injected_builtin_logical_plan_matches_default_wrapper() {
        let pipeline = pipeline_with_transformations([
            TransformationType::UpperCase,
            TransformationType::Add,
            TransformationType::Filter,
            TransformationType::Aggregate,
            TransformationType::SqlQuery,
            TransformationType::Custom("PluginTransform".to_string()),
        ]);
        let semantics = BuiltinTransformationSemantics::new();

        let default_plan = LogicalPlan::from_pipeline(&pipeline);
        let injected_plan = LogicalPlan::from_pipeline_with_semantics(&pipeline, &semantics);

        assert_eq!(default_plan, injected_plan);
    }

    #[test]
    fn injected_logical_provider_controls_operation_kind() {
        let pipeline = pipeline_with_transformations([TransformationType::UpperCase]);
        let semantics =
            crate::transformation_semantics::test_support::RejectingTransformationSemantics::new(
                TransformationType::UpperCase,
            );

        let plan = LogicalPlan::from_pipeline_with_semantics(&pipeline, &semantics);

        assert!(matches!(
            plan.nodes[0].operations.as_slice(),
            [LogicalOperation::Sort(_)]
        ));
    }

    fn pipeline_with_transformations<const N: usize>(types: [TransformationType; N]) -> Pipeline {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new("node_1".try_into().expect("valid fixture ID"), "Node 1");
        for type_name in types {
            node.transformations.push(Transformation {
                type_name,
                column: "value".to_string(),
                enabled: true,
                ..Default::default()
            });
        }
        pipeline.pipeline.push(node);
        pipeline
    }
}
