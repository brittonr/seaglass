//! Runtime facts captured when a node last executed successfully.
//!
//! Incremental pipeline runs compare a stamp with the node's current
//! execution-relevant configuration and with the identities of its current
//! input/output frames to decide whether re-execution can be skipped. Frame
//! identity is allocation identity (never a content digest), so a stamp never
//! keeps frame data alive and never costs a pass over frame cells.

use super::input_source::InputSource;
use super::node::Node;
use super::transformation::Transformation;
use super::validation_item::Validation;
use crate::shared_df::{FrameIdentity, SharedDataFrame};

/// Input frames one node execution consumes.
#[derive(Debug, Clone, Copy, Default)]
pub struct NodeRunInputs<'a> {
    /// Primary input frame resolved from the node's input source.
    pub primary: Option<&'a SharedDataFrame>,
    /// Secondary (join) input frame resolved from the node's join source.
    pub join: Option<&'a SharedDataFrame>,
    /// SQL additional-table inputs in their planned source order.
    pub additional_tables: &'a [Option<SharedDataFrame>],
}

/// Execution-relevant node configuration captured at execution time.
///
/// Compared field by field instead of through `Node::config_digest`, which
/// intentionally covers only cache-key fields and omits execution semantics
/// such as WHERE clauses and output modes.
#[derive(Debug, Clone, PartialEq)]
struct NodeRunConfig {
    input_source: InputSource,
    join_source: Option<InputSource>,
    transformations: Vec<Transformation>,
    validations: Vec<Validation>,
}

impl NodeRunConfig {
    fn of(node: &Node) -> Self {
        Self {
            input_source: node.input_source.clone(),
            join_source: node.join_source.clone(),
            transformations: node.transformations.clone(),
            validations: node.validations.clone(),
        }
    }

    fn matches(&self, node: &Node) -> bool {
        self.input_source == node.input_source
            && self.join_source == node.join_source
            && self.transformations == node.transformations
            && self.validations == node.validations
    }
}

/// Configuration and frame identities of a node's last successful execution.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeRunStamp {
    config: NodeRunConfig,
    primary_input: Option<FrameIdentity>,
    join_input: Option<FrameIdentity>,
    additional_tables: Vec<Option<FrameIdentity>>,
    split_unmatched_output: Option<FrameIdentity>,
    output: FrameIdentity,
    validation_report_digest: Option<blake3::Hash>,
}

impl NodeRunStamp {
    /// Capture a stamp right after `node` executed successfully on `inputs`.
    ///
    /// Returns `None` when the node holds no output frame, because such an
    /// execution cannot be reused.
    pub fn capture(node: &Node, inputs: NodeRunInputs<'_>) -> Option<Self> {
        let output = node.output_df.as_ref()?;
        Some(Self {
            config: NodeRunConfig::of(node),
            primary_input: inputs.primary.map(FrameIdentity::of),
            join_input: inputs.join.map(FrameIdentity::of),
            additional_tables: inputs
                .additional_tables
                .iter()
                .map(|frame| frame.as_ref().map(FrameIdentity::of))
                .collect(),
            output: FrameIdentity::of(output),
            split_unmatched_output: node.split_unmatched_df.as_ref().map(FrameIdentity::of),
            validation_report_digest: node
                .validation_report
                .as_ref()
                .map(|report| report.content_digest()),
        })
    }

    /// Return true when re-executing `node` on `inputs` would repeat this
    /// stamped execution: same configuration and input frame allocations, with
    /// the output allocations (including a ConditionalSplit unmatched branch)
    /// and validation-report contents still intact.
    pub fn is_current(&self, node: &Node, inputs: NodeRunInputs<'_>) -> bool {
        self.config.matches(node)
            && same_frame(self.primary_input.as_ref(), inputs.primary)
            && same_frame(self.join_input.as_ref(), inputs.join)
            && self.additional_tables.len() == inputs.additional_tables.len()
            && self
                .additional_tables
                .iter()
                .zip(inputs.additional_tables)
                .all(|(stamped, current)| same_frame(stamped.as_ref(), current.as_ref()))
            && node
                .output_df
                .as_ref()
                .is_some_and(|output| self.output.is(output))
            && same_frame(
                self.split_unmatched_output.as_ref(),
                node.split_unmatched_df.as_ref(),
            )
            && self.validation_report_digest
                == node
                    .validation_report
                    .as_ref()
                    .map(|report| report.content_digest())
    }
}

fn same_frame(stamped: Option<&FrameIdentity>, current: Option<&SharedDataFrame>) -> bool {
    match (stamped, current) {
        (Some(identity), Some(frame)) => identity.is(frame),
        (None, None) => true,
        _ => false,
    }
}
