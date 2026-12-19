//! Unified input resolution for pipeline nodes.
//!
//! Functional core: pure input-resolution plans plus an explicit adapter seam.
//! HashMap lookup remains the compatibility shell for the unified orchestrator.

use std::collections::HashMap;

use super::ExecutorError;
use crate::schema::Node;
use crate::InputSource;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputSlot {
    Initial,
    NodeOutput { key: String, missing: MissingInput },
    SplitUnmatched { key: String, missing: MissingInput },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissingInput {
    PrimaryNode {
        source_id: String,
        node_name: String,
    },
    JoinNode {
        source_id: String,
        node_name: String,
    },
    SplitUnmatched {
        source_id: String,
        node_name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputResolutionPlan {
    pub primary: InputSlot,
    pub join: Option<InputSlot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedNodeInputs<T> {
    pub primary: T,
    pub join: Option<T>,
}

impl<T> ResolvedNodeInputs<T> {
    pub fn new(primary: T, join: Option<T>) -> Self {
        Self { primary, join }
    }

    pub fn into_tuple(self) -> (T, Option<T>) {
        (self.primary, self.join)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NodeInputResolutionRequest<'a> {
    pub node_name: &'a str,
    pub primary_source: &'a InputSource,
    pub join_source: Option<&'a InputSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InputResolutionError {
    #[error("Input source '{source_id}' not found for node '{node_name}'")]
    MissingPrimaryNode {
        source_id: String,
        node_name: String,
    },

    #[error("Join source '{source_id}' not found for node '{node_name}'")]
    MissingJoinNode {
        source_id: String,
        node_name: String,
    },

    #[error("Node '{source_id}' has no split unmatched output for node '{node_name}'")]
    MissingSplitUnmatched {
        source_id: String,
        node_name: String,
    },
}

pub trait InputValueAdapter<T: Clone> {
    fn initial_input(&self) -> T;
    fn node_output(&self, key: &str) -> Option<T>;
}

pub fn plan_node_input_resolution(request: NodeInputResolutionRequest<'_>) -> InputResolutionPlan {
    let primary = slot_for_source(request.node_name, request.primary_source, InputUse::Primary);
    let join = request
        .join_source
        .map(|source| slot_for_source(request.node_name, source, InputUse::Join));
    InputResolutionPlan { primary, join }
}

pub fn resolve_node_inputs_with_adapter<T: Clone>(
    plan: &InputResolutionPlan,
    adapter: &impl InputValueAdapter<T>,
) -> Result<ResolvedNodeInputs<T>, InputResolutionError> {
    let primary = resolve_slot(&plan.primary, adapter)?;
    let join = match &plan.join {
        Some(slot) => Some(resolve_slot(slot, adapter)?),
        None => None,
    };
    Ok(ResolvedNodeInputs::new(primary, join))
}

/// Resolve the primary and optional join inputs for a node.
///
/// Generic over the value type so callers can use `SharedDataFrame`,
/// `LazyFrame`, `NodeInput`, or any other `Clone` type stored in their
/// output map. This compatibility shell adapts a HashMap into the explicit
/// input adapter seam.
///
/// `initial_input` is the pipeline's starting data (file/original).
///
/// Returns `(primary_input, join_input)`.
pub fn resolve_node_inputs<T: Clone>(
    node: &Node,
    node_outputs: &HashMap<String, T>,
    initial_input: &T,
) -> Result<(T, Option<T>), ExecutorError> {
    debug_assert_ne!(
        node.name.trim().len(),
        0,
        "input node name must not be empty"
    );

    let request = NodeInputResolutionRequest {
        node_name: &node.name,
        primary_source: &node.input_source,
        join_source: node
            .join_source
            .as_ref()
            .filter(|_| node.has_enabled_join()),
    };
    let plan = plan_node_input_resolution(request);
    let adapter = HashMapInputAdapter {
        node_outputs,
        initial_input,
    };
    resolve_node_inputs_with_adapter(&plan, &adapter)
        .map(ResolvedNodeInputs::into_tuple)
        .map_err(input_resolution_error_to_executor)
}

#[derive(Debug, Clone, Copy)]
enum InputUse {
    Primary,
    Join,
}

struct HashMapInputAdapter<'a, T> {
    node_outputs: &'a HashMap<String, T>,
    initial_input: &'a T,
}

impl<T: Clone> InputValueAdapter<T> for HashMapInputAdapter<'_, T> {
    fn initial_input(&self) -> T {
        self.initial_input.clone()
    }

    fn node_output(&self, key: &str) -> Option<T> {
        self.node_outputs.get(key).cloned()
    }
}

fn slot_for_source(node_name: &str, source: &InputSource, input_use: InputUse) -> InputSlot {
    match source {
        InputSource::File | InputSource::Original => InputSlot::Initial,
        InputSource::Node(source_id) => InputSlot::NodeOutput {
            key: source_id.to_string(),
            missing: missing_node(source_id, node_name, input_use),
        },
        InputSource::NodeUnmatched(source_id) => InputSlot::SplitUnmatched {
            key: unmatched_key(source_id),
            missing: MissingInput::SplitUnmatched {
                source_id: source_id.to_string(),
                node_name: node_name.to_string(),
            },
        },
    }
}

fn missing_node(source_id: &str, node_name: &str, input_use: InputUse) -> MissingInput {
    match input_use {
        InputUse::Primary => MissingInput::PrimaryNode {
            source_id: source_id.to_string(),
            node_name: node_name.to_string(),
        },
        InputUse::Join => MissingInput::JoinNode {
            source_id: source_id.to_string(),
            node_name: node_name.to_string(),
        },
    }
}

fn unmatched_key(source_id: &str) -> String {
    format!("{source_id}:unmatched")
}

fn resolve_slot<T: Clone>(
    slot: &InputSlot,
    adapter: &impl InputValueAdapter<T>,
) -> Result<T, InputResolutionError> {
    match slot {
        InputSlot::Initial => Ok(adapter.initial_input()),
        InputSlot::NodeOutput { key, missing } | InputSlot::SplitUnmatched { key, missing } => {
            adapter
                .node_output(key)
                .ok_or_else(|| missing_input_error(missing))
        }
    }
}

fn missing_input_error(missing: &MissingInput) -> InputResolutionError {
    match missing {
        MissingInput::PrimaryNode {
            source_id,
            node_name,
        } => InputResolutionError::MissingPrimaryNode {
            source_id: source_id.clone(),
            node_name: node_name.clone(),
        },
        MissingInput::JoinNode {
            source_id,
            node_name,
        } => InputResolutionError::MissingJoinNode {
            source_id: source_id.clone(),
            node_name: node_name.clone(),
        },
        MissingInput::SplitUnmatched {
            source_id,
            node_name,
        } => InputResolutionError::MissingSplitUnmatched {
            source_id: source_id.clone(),
            node_name: node_name.clone(),
        },
    }
}

fn input_resolution_error_to_executor(error: InputResolutionError) -> ExecutorError {
    ExecutorError::PipelineExecution(error.to_string())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use polars::prelude::*;
    use seaglass_dataframe_model::shared_df::{IntoSharedDataFrame, SharedDataFrame};
    use seaglass_types::pipeline::Node;

    const TARGET_NODE_ID: &str = "t";
    const TARGET_NODE_NAME: &str = "T";
    const NODE_ONE: &str = "n1";
    const NODE_TWO: &str = "n2";
    const NODE_ONE_UNMATCHED_KEY: &str = "n1:unmatched";
    const MISSING_NODE: &str = "missing";
    const MISSING_UNMATCHED_NODE: &str = "n99";
    const MISSING_JOIN_NODE: &str = "gone";
    const INITIAL_VALUE: &str = "initial";

    #[derive(Debug)]
    struct FakeAdapter {
        outputs: HashMap<String, &'static str>,
        initial: &'static str,
    }

    impl InputValueAdapter<&'static str> for FakeAdapter {
        fn initial_input(&self) -> &'static str {
            self.initial
        }

        fn node_output(&self, key: &str) -> Option<&'static str> {
            self.outputs.get(key).copied()
        }
    }

    fn fake_adapter() -> FakeAdapter {
        FakeAdapter {
            outputs: HashMap::from([
                (NODE_ONE.to_string(), "node-one"),
                (NODE_ONE_UNMATCHED_KEY.to_string(), "node-one-unmatched"),
            ]),
            initial: INITIAL_VALUE,
        }
    }

    fn empty_df() -> SharedDataFrame {
        DataFrame::empty().into_shared()
    }

    fn named_df(tag: &str) -> SharedDataFrame {
        let s = Series::new(tag.into(), &[tag]);
        DataFrame::new(1, vec![Column::from(s)])
            .unwrap()
            .into_shared()
    }

    fn make_outputs() -> HashMap<String, SharedDataFrame> {
        let mut map = HashMap::new();
        map.insert(NODE_ONE.to_string(), named_df(NODE_ONE));
        map.insert(NODE_TWO.to_string(), named_df(NODE_TWO));
        map.insert(NODE_ONE_UNMATCHED_KEY.to_string(), named_df("n1u"));
        map
    }

    fn joined_node() -> Node {
        let mut node = Node::new(
            (TARGET_NODE_ID).try_into().expect("valid fixture ID"),
            TARGET_NODE_NAME,
        );
        node.transformations
            .push(seaglass_types::pipeline::Transformation::new(
                "Join",
                "*",
                "join inputs",
            ));
        node
    }

    #[test]
    fn pure_plan_describes_primary_and_join_slots() {
        let primary_source =
            InputSource::Node((NODE_ONE.to_string()).try_into().expect("valid fixture ID"));
        let join_source = InputSource::NodeUnmatched(
            (NODE_ONE.to_string()).try_into().expect("valid fixture ID"),
        );
        let plan = plan_node_input_resolution(NodeInputResolutionRequest {
            node_name: TARGET_NODE_NAME,
            primary_source: &primary_source,
            join_source: Some(&join_source),
        });

        assert_eq!(
            plan.primary,
            InputSlot::NodeOutput {
                key: NODE_ONE.to_string(),
                missing: MissingInput::PrimaryNode {
                    source_id: NODE_ONE.to_string(),
                    node_name: TARGET_NODE_NAME.to_string(),
                }
            }
        );
        assert_eq!(
            plan.join,
            Some(InputSlot::SplitUnmatched {
                key: NODE_ONE_UNMATCHED_KEY.to_string(),
                missing: MissingInput::SplitUnmatched {
                    source_id: NODE_ONE.to_string(),
                    node_name: TARGET_NODE_NAME.to_string(),
                }
            })
        );
    }

    #[test]
    fn adapter_seam_resolves_valid_plan_with_fake_adapter() {
        let primary_source =
            InputSource::Node((NODE_ONE.to_string()).try_into().expect("valid fixture ID"));
        let plan = plan_node_input_resolution(NodeInputResolutionRequest {
            node_name: TARGET_NODE_NAME,
            primary_source: &primary_source,
            join_source: Some(&InputSource::Original),
        });

        let resolved = resolve_node_inputs_with_adapter(&plan, &fake_adapter())
            .expect("fake adapter has requested primary output");

        assert_eq!(resolved.primary, "node-one");
        assert_eq!(resolved.join, Some(INITIAL_VALUE));
    }

    #[test]
    fn adapter_seam_reports_missing_output_without_panicking() {
        let primary_source = InputSource::Node(
            (MISSING_NODE.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );
        let plan = plan_node_input_resolution(NodeInputResolutionRequest {
            node_name: TARGET_NODE_NAME,
            primary_source: &primary_source,
            join_source: None,
        });

        let error = resolve_node_inputs_with_adapter(&plan, &fake_adapter())
            .expect_err("fake adapter is missing requested output");

        assert_eq!(
            error,
            InputResolutionError::MissingPrimaryNode {
                source_id: MISSING_NODE.to_string(),
                node_name: TARGET_NODE_NAME.to_string(),
            }
        );
    }

    // -- primary input -------------------------------------------------------

    #[test]
    fn file_source_returns_initial() {
        let node = Node::new(
            (TARGET_NODE_ID).try_into().expect("valid fixture ID"),
            TARGET_NODE_NAME,
        );
        // Default input_source is Original
        let initial = empty_df();
        let (primary, _) = resolve_node_inputs(&node, &HashMap::new(), &initial).unwrap();
        assert_eq!(primary.width(), initial.width());
    }

    #[test]
    fn node_source_looks_up_output() {
        let mut node = Node::new(
            (TARGET_NODE_ID).try_into().expect("valid fixture ID"),
            TARGET_NODE_NAME,
        );
        node.input_source =
            InputSource::Node((NODE_ONE.to_string()).try_into().expect("valid fixture ID"));
        let outputs = make_outputs();
        let initial = empty_df();
        let (primary, _) = resolve_node_inputs(&node, &outputs, &initial).unwrap();
        // Should get the n1 DataFrame, not the initial
        assert_eq!(primary.get_column_names()[0].as_str(), NODE_ONE);
    }

    #[test]
    fn node_unmatched_source_uses_key_convention() {
        let mut node = Node::new(
            (TARGET_NODE_ID).try_into().expect("valid fixture ID"),
            TARGET_NODE_NAME,
        );
        node.input_source = InputSource::NodeUnmatched(
            (NODE_ONE.to_string()).try_into().expect("valid fixture ID"),
        );
        let outputs = make_outputs();
        let initial = empty_df();
        let (primary, _) = resolve_node_inputs(&node, &outputs, &initial).unwrap();
        assert_eq!(primary.get_column_names()[0].as_str(), "n1u");
    }

    #[test]
    fn missing_node_source_errors() {
        let mut node = Node::new(
            (TARGET_NODE_ID).try_into().expect("valid fixture ID"),
            TARGET_NODE_NAME,
        );
        node.input_source = InputSource::Node(
            (MISSING_NODE.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );
        let result = resolve_node_inputs(
            &node,
            &HashMap::<String, SharedDataFrame>::new(),
            &empty_df(),
        );
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(
            msg.contains("Input source 'missing' not found"),
            "got: {msg}"
        );
    }

    #[test]
    fn missing_unmatched_errors() {
        let mut node = Node::new(
            (TARGET_NODE_ID).try_into().expect("valid fixture ID"),
            TARGET_NODE_NAME,
        );
        node.input_source = InputSource::NodeUnmatched(
            (MISSING_UNMATCHED_NODE.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );
        let result = resolve_node_inputs(
            &node,
            &HashMap::<String, SharedDataFrame>::new(),
            &empty_df(),
        );
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("no split unmatched output"), "got: {msg}");
    }

    // -- join input ----------------------------------------------------------

    #[test]
    fn no_join_source_returns_none() {
        let node = Node::new(
            (TARGET_NODE_ID).try_into().expect("valid fixture ID"),
            TARGET_NODE_NAME,
        );
        let (_, join) = resolve_node_inputs(
            &node,
            &HashMap::<String, SharedDataFrame>::new(),
            &empty_df(),
        )
        .unwrap();
        assert!(join.is_none());
    }

    #[test]
    fn join_source_node_looks_up_output() {
        let mut node = joined_node();
        node.join_source = Some(InputSource::Node(
            (NODE_TWO.to_string()).try_into().expect("valid fixture ID"),
        ));
        let outputs = make_outputs();
        let initial = empty_df();
        let (_, join) = resolve_node_inputs(&node, &outputs, &initial).unwrap();
        let join_df = join.unwrap();
        assert_eq!(join_df.get_column_names()[0].as_str(), NODE_TWO);
    }

    #[test]
    fn join_source_original_returns_initial() {
        let mut node = joined_node();
        node.join_source = Some(InputSource::Original);
        let initial = named_df("init");
        let (_, join) = resolve_node_inputs(&node, &HashMap::new(), &initial).unwrap();
        let join_df = join.unwrap();
        assert_eq!(join_df.get_column_names()[0].as_str(), "init");
    }

    #[test]
    fn join_source_missing_errors() {
        let mut node = joined_node();
        node.join_source = Some(InputSource::Node(
            (MISSING_JOIN_NODE.to_string())
                .try_into()
                .expect("valid fixture ID"),
        ));
        let result = resolve_node_inputs(
            &node,
            &HashMap::<String, SharedDataFrame>::new(),
            &empty_df(),
        );
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("Join source 'gone' not found"), "got: {msg}");
    }
}
