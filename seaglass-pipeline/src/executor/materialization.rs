//! Materialization policy and unified node I/O types.
//!
//! Functional core: pure types and decision logic. No I/O, no logging.

use polars::prelude::{IntoLazy, LazyFrame};
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_dataframe_model::shared_df::{IntoSharedDataFrame, SharedDataFrame};
use seaglass_types::pipeline::validation_report::ValidationReport;

use super::ExecutorError;

// ---------------------------------------------------------------------------
// NodeInput — what a node receives and produces
// ---------------------------------------------------------------------------

/// A pipeline value that is either lazy (deferred) or materialized (collected).
///
/// Used as both input and output for `NodeProcessor::process()`. The orchestrator
/// decides when to force materialization based on `MaterializationPolicy`.
///
/// `Clone` is cheap: `LazyFrame::clone()` clones the plan (not data),
/// `SharedDataFrame::clone()` bumps a reference count.
#[allow(
    clippy::large_enum_variant,
    reason = "boxing LazyFrame would break the public NodeInput variant contract"
)]
pub enum NodeInput {
    /// A deferred computation — no data has been collected yet.
    Lazy(LazyFrame),
    /// A fully materialized DataFrame.
    Materialized(SharedDataFrame),
}

impl NodeInput {
    /// Force collection. Returns the existing `SharedDataFrame` if already
    /// materialized, or collects the `LazyFrame` into one.
    pub fn materialize(self) -> Result<SharedDataFrame, ExecutorError> {
        match self {
            Self::Materialized(df) => Ok(df),
            Self::Lazy(lf) => {
                let df = lf.collect_in_memory().map_err(|e| {
                    ExecutorError::TransformationFailed(format!(
                        "Failed to collect lazy frame: {e}"
                    ))
                })?;
                Ok(df.into_shared())
            }
        }
    }

    /// Get a `LazyFrame` view. Wraps a materialized DataFrame with `.lazy()`.
    pub fn to_lazy(&self) -> LazyFrame {
        match self {
            Self::Lazy(lf) => lf.clone(),
            Self::Materialized(df) => df.as_ref().clone().lazy(),
        }
    }

    /// True when the value has already been collected.
    pub fn is_materialized(&self) -> bool {
        matches!(self, Self::Materialized(_))
    }
}

impl Clone for NodeInput {
    fn clone(&self) -> Self {
        match self {
            Self::Lazy(lf) => Self::Lazy(lf.clone()),
            Self::Materialized(df) => Self::Materialized(df.clone()),
        }
    }
}

impl std::fmt::Debug for NodeInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Lazy(_) => write!(f, "NodeInput::Lazy(<LazyFrame>)"),
            Self::Materialized(df) => {
                write!(f, "NodeInput::Materialized({}x{})", df.height(), df.width())
            }
        }
    }
}

// ---------------------------------------------------------------------------
// NodeOutput — what NodeProcessor returns
// ---------------------------------------------------------------------------

/// Result of processing a single node.
pub struct NodeOutput {
    /// Primary output (matched rows if split, all rows otherwise).
    pub primary: NodeInput,
    /// Unmatched rows from ConditionalSplit. `None` when no split occurred.
    pub unmatched: Option<NodeInput>,
    /// Validation report — always present, empty when node has no rules.
    pub validation_report: ValidationReport,
    /// Rows that failed a rule, when the pipeline configures a rejected-rows output.
    pub rejected_rows: Option<polars::prelude::DataFrame>,
}

impl std::fmt::Debug for NodeOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NodeOutput")
            .field("primary", &self.primary)
            .field("unmatched", &self.unmatched)
            .field("errors", &self.validation_report.issue_counts().errors)
            .field("warnings", &self.validation_report.issue_counts().warnings)
            .field(
                "rejected_rows",
                &self
                    .rejected_rows
                    .as_ref()
                    .map(|frame| (frame.height(), frame.width())),
            )
            .finish()
    }
}

// ---------------------------------------------------------------------------
// MaterializationPolicy — when to collect lazy frames
// ---------------------------------------------------------------------------

/// Controls when the orchestrator forces lazy frames to materialize.
///
/// The policy is selected once at the start of pipeline execution based on
/// `ExecutionOptions`, then queried per-node by the orchestrator loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterializationPolicy {
    /// Materialize only at the final node. Default fast path.
    Lazy,

    /// Materialize after every node. Enables memory tracking and caching.
    Eager,

    /// Materialize at checkpoint nodes (validation, join source, join node, split).
    /// Stay lazy elsewhere. Replacement for the fully-lazy path's ad-hoc
    /// materialization logic.
    Checkpoint,

    /// Legacy compatibility variant for callers that still request an
    /// explicit streaming boundary. The unified planner usually normalizes
    /// streaming runs to Checkpoint/Eager plus explicit barrier nodes.
    Streaming,
}

/// Explicit facts for one pure materialization decision.
pub struct MaterializationDecisionInput<'a> {
    pub policy: MaterializationPolicy,
    pub node: &'a seaglass_types::pipeline::Node,
    pub is_join_source: bool,
}

/// Structured reason returned by the pure materialization decision core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterializationDecisionReason {
    EagerPolicy,
    StreamingPolicy,
    ValidationCheckpoint,
    JoinSourceCheckpoint,
    JoinNodeCheckpoint,
    ConditionalSplitCheckpoint,
    LazyNoCheckpointRequired,
    CheckpointNoDataRequired,
}

/// Structured pure decision for one node output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterializationDecision {
    pub materialize: bool,
    pub reason: MaterializationDecisionReason,
}

impl MaterializationDecision {
    const fn materialize(reason: MaterializationDecisionReason) -> Self {
        Self {
            materialize: true,
            reason,
        }
    }

    const fn skip(reason: MaterializationDecisionReason) -> Self {
        Self {
            materialize: false,
            reason,
        }
    }
}

/// Functional core: decide whether one node output must be materialized and why.
pub fn decide_materialization(input: MaterializationDecisionInput<'_>) -> MaterializationDecision {
    match input.policy {
        MaterializationPolicy::Eager => {
            return MaterializationDecision::materialize(
                MaterializationDecisionReason::EagerPolicy,
            );
        }
        MaterializationPolicy::Streaming => {
            return MaterializationDecision::materialize(
                MaterializationDecisionReason::StreamingPolicy,
            );
        }
        MaterializationPolicy::Lazy | MaterializationPolicy::Checkpoint => {}
    }

    if !input.node.validations.is_empty() {
        return MaterializationDecision::materialize(
            MaterializationDecisionReason::ValidationCheckpoint,
        );
    }
    if input.is_join_source {
        return MaterializationDecision::materialize(
            MaterializationDecisionReason::JoinSourceCheckpoint,
        );
    }
    if input.node.has_enabled_join() {
        // NodeProcessor returns a lazy join plan; collecting it here keeps
        // join outputs stored and digested exactly as before.
        return MaterializationDecision::materialize(
            MaterializationDecisionReason::JoinNodeCheckpoint,
        );
    }
    if input.node.has_enabled_conditional_split() {
        return MaterializationDecision::materialize(
            MaterializationDecisionReason::ConditionalSplitCheckpoint,
        );
    }

    match input.policy {
        MaterializationPolicy::Lazy => {
            MaterializationDecision::skip(MaterializationDecisionReason::LazyNoCheckpointRequired)
        }
        MaterializationPolicy::Checkpoint => {
            MaterializationDecision::skip(MaterializationDecisionReason::CheckpointNoDataRequired)
        }
        MaterializationPolicy::Eager => {
            MaterializationDecision::materialize(MaterializationDecisionReason::EagerPolicy)
        }
        MaterializationPolicy::Streaming => {
            MaterializationDecision::materialize(MaterializationDecisionReason::StreamingPolicy)
        }
    }
}

/// Compatibility wrapper: decide whether one node output must be materialized.
pub fn should_materialize_node(input: MaterializationDecisionInput<'_>) -> bool {
    decide_materialization(input).materialize
}

impl MaterializationPolicy {
    /// Decide whether the orchestrator should force materialization after
    /// processing `node`.
    ///
    /// `is_join_source` is true when another node references this node's
    /// output as its `join_source`.
    pub fn should_materialize(
        &self,
        node: &seaglass_types::pipeline::Node,
        is_join_source: bool,
    ) -> bool {
        should_materialize_node(MaterializationDecisionInput {
            policy: *self,
            node,
            is_join_source,
        })
    }

    /// Derive the policy from execution options.
    ///
    /// Priority order:
    /// 1. Streaming enabled → `Streaming`
    /// 2. Memory tracking or caching requested → `Eager`
    /// 3. Lazy execution disabled → `Eager`
    /// 4. Default → `Checkpoint`
    pub fn from_options(options: &super::ExecutionOptions) -> Self {
        if options.enable_streaming {
            return Self::Streaming;
        }
        if options.track_memory || options.enable_cache {
            return Self::Eager;
        }
        if !options.fully_lazy_execution {
            return Self::Eager;
        }
        Self::Checkpoint
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::executor::ExecutionOptions;

    const TEST_NODE_ID: &str = "test-node";
    const TEST_NODE_NAME: &str = "Test";

    #[derive(Debug, Clone, Copy)]
    struct TestNodeOptions {
        has_validation: bool,
        has_split: bool,
    }

    const PLAIN_TEST_NODE: TestNodeOptions = TestNodeOptions {
        has_validation: false,
        has_split: false,
    };
    const VALIDATED_TEST_NODE: TestNodeOptions = TestNodeOptions {
        has_validation: true,
        has_split: false,
    };
    const SPLIT_TEST_NODE: TestNodeOptions = TestNodeOptions {
        has_validation: false,
        has_split: true,
    };

    /// Build a minimal `Node` with optional validation and split flags.
    fn make_node(options: TestNodeOptions) -> seaglass_types::pipeline::Node {
        use seaglass_types::pipeline::Node;
        debug_assert_ne!(
            TEST_NODE_ID.trim().len(),
            0,
            "test node id must not be empty"
        );
        debug_assert_ne!(
            TEST_NODE_NAME.trim().len(),
            0,
            "test node name must not be empty"
        );

        let mut node = Node::new(
            (TEST_NODE_ID).try_into().expect("valid fixture ID"),
            TEST_NODE_NAME,
        );
        if options.has_validation {
            node.validations.push(seaglass_types::pipeline::Validation {
                name: "not_null_check".to_string(),
                description: None,
                expression: Some("col IS NOT NULL".to_string()),
                column: Some("col".to_string()),
                severity: Some("error".to_string()),
                active: true,
                where_clause: None,
                enabled: true,
                error_message: String::new(),
                mode: Default::default(),
                index: 0,
                color: None,
                tags: Vec::new(),
            });
        }
        if options.has_split {
            node.transformations
                .push(seaglass_types::pipeline::transformation::Transformation {
                    type_name: seaglass_types::parsed::TransformationType::ConditionalSplit,
                    column: String::new(),
                    enabled: true,
                    ..Default::default()
                });
        }
        node
    }

    // -- should_materialize --------------------------------------------------

    #[test]
    fn eager_always_materializes() {
        let node = make_node(PLAIN_TEST_NODE);
        assert!(MaterializationPolicy::Eager.should_materialize(&node, false));
    }

    #[test]
    fn decision_core_materializes_required_checkpoint_node() {
        let node = make_node(VALIDATED_TEST_NODE);
        let input = MaterializationDecisionInput {
            policy: MaterializationPolicy::Checkpoint,
            node: &node,
            is_join_source: false,
        };

        let decision = decide_materialization(input);

        assert!(decision.materialize);
        assert_eq!(
            decision.reason,
            MaterializationDecisionReason::ValidationCheckpoint
        );
    }

    #[test]
    fn decision_core_skips_plain_lazy_node() {
        let node = make_node(PLAIN_TEST_NODE);
        let input = MaterializationDecisionInput {
            policy: MaterializationPolicy::Lazy,
            node: &node,
            is_join_source: false,
        };

        let decision = decide_materialization(input);

        assert!(!decision.materialize);
        assert_eq!(
            decision.reason,
            MaterializationDecisionReason::LazyNoCheckpointRequired
        );
    }

    #[test]
    fn decision_core_skips_plain_checkpoint_node_with_reason() {
        let node = make_node(PLAIN_TEST_NODE);
        let input = MaterializationDecisionInput {
            policy: MaterializationPolicy::Checkpoint,
            node: &node,
            is_join_source: false,
        };

        let decision = decide_materialization(input);

        assert!(!decision.materialize);
        assert_eq!(
            decision.reason,
            MaterializationDecisionReason::CheckpointNoDataRequired
        );
    }

    #[test]
    fn decision_core_prefers_validation_reason_for_multiple_requirements() {
        let node = make_node(VALIDATED_TEST_NODE);
        let input = MaterializationDecisionInput {
            policy: MaterializationPolicy::Checkpoint,
            node: &node,
            is_join_source: true,
        };

        let decision = decide_materialization(input);

        assert!(decision.materialize);
        assert_eq!(
            decision.reason,
            MaterializationDecisionReason::ValidationCheckpoint
        );
    }

    #[test]
    fn streaming_always_materializes() {
        let node = make_node(PLAIN_TEST_NODE);
        assert!(MaterializationPolicy::Streaming.should_materialize(&node, false));
    }

    #[test]
    fn lazy_skips_plain_node() {
        let node = make_node(PLAIN_TEST_NODE);
        assert!(!MaterializationPolicy::Lazy.should_materialize(&node, false));
    }

    #[test]
    fn checkpoint_skips_plain_node() {
        let node = make_node(PLAIN_TEST_NODE);
        assert!(!MaterializationPolicy::Checkpoint.should_materialize(&node, false));
    }

    #[test]
    fn lazy_materializes_validation() {
        let node = make_node(VALIDATED_TEST_NODE);
        assert!(MaterializationPolicy::Lazy.should_materialize(&node, false));
    }

    #[test]
    fn checkpoint_materializes_validation() {
        let node = make_node(VALIDATED_TEST_NODE);
        assert!(MaterializationPolicy::Checkpoint.should_materialize(&node, false));
    }

    #[test]
    fn lazy_materializes_join_source() {
        let node = make_node(PLAIN_TEST_NODE);
        assert!(MaterializationPolicy::Lazy.should_materialize(&node, true));
    }

    #[test]
    fn checkpoint_materializes_split() {
        let node = make_node(SPLIT_TEST_NODE);
        assert!(MaterializationPolicy::Checkpoint.should_materialize(&node, false));
    }

    #[test]
    fn lazy_policies_materialize_only_enabled_join_nodes() {
        let mut node = make_node(PLAIN_TEST_NODE);
        node.transformations
            .push(seaglass_types::pipeline::transformation::Transformation {
                type_name: seaglass_types::parsed::TransformationType::Join,
                column: String::new(),
                enabled: true,
                ..Default::default()
            });
        for policy in [
            MaterializationPolicy::Lazy,
            MaterializationPolicy::Checkpoint,
        ] {
            let decision = decide_materialization(MaterializationDecisionInput {
                policy,
                node: &node,
                is_join_source: false,
            });
            assert!(decision.materialize, "{policy:?}");
            assert_eq!(
                decision.reason,
                MaterializationDecisionReason::JoinNodeCheckpoint
            );
        }

        node.transformations[0].enabled = false;
        assert!(!MaterializationPolicy::Checkpoint.should_materialize(&node, false));
    }

    // -- from_options --------------------------------------------------------

    #[test]
    fn from_options_streaming() {
        let opts = ExecutionOptions {
            enable_streaming: true,
            ..Default::default()
        };
        assert_eq!(
            MaterializationPolicy::from_options(&opts),
            MaterializationPolicy::Streaming
        );
    }

    #[test]
    fn from_options_track_memory_forces_eager() {
        let opts = ExecutionOptions {
            track_memory: true,
            ..Default::default()
        };
        assert_eq!(
            MaterializationPolicy::from_options(&opts),
            MaterializationPolicy::Eager
        );
    }

    #[test]
    fn from_options_cache_forces_eager() {
        let opts = ExecutionOptions {
            enable_cache: true,
            ..Default::default()
        };
        assert_eq!(
            MaterializationPolicy::from_options(&opts),
            MaterializationPolicy::Eager
        );
    }

    #[test]
    fn from_options_not_lazy_forces_eager() {
        let opts = ExecutionOptions {
            fully_lazy_execution: false,
            ..Default::default()
        };
        assert_eq!(
            MaterializationPolicy::from_options(&opts),
            MaterializationPolicy::Eager
        );
    }

    #[test]
    fn from_options_default_is_checkpoint() {
        let opts = ExecutionOptions::default();
        // Default has fully_lazy_execution = true, no streaming/cache/tracking
        assert_eq!(
            MaterializationPolicy::from_options(&opts),
            MaterializationPolicy::Checkpoint
        );
    }

    #[test]
    fn from_options_streaming_trumps_cache() {
        let opts = ExecutionOptions {
            enable_streaming: true,
            enable_cache: true,
            ..Default::default()
        };
        assert_eq!(
            MaterializationPolicy::from_options(&opts),
            MaterializationPolicy::Streaming
        );
    }
}
