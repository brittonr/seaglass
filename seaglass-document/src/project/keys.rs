//! Automerge key constants for EditorGraph document schema.

/// Top-level key under root for the editor graph sub-tree.
pub const EDITOR_GRAPH: &str = "editor_graph";

// Graph structure keys
pub const NODES: &str = "nodes";
pub const EDGES: &str = "edges";
pub const COMPATIBILITY_POLICY: &str = "compatibility_policy";
pub const POLICY_STRICT: &str = "strict";
pub const POLICY_SEAGLASS: &str = "seaglass";

// EditorNode keys
pub const NODE_ID: &str = "node_id";
pub const LABEL: &str = "label";
pub const X: &str = "x";
pub const Y: &str = "y";
pub const INPUT_PORTS: &str = "input_ports";
pub const OUTPUT_PORTS: &str = "output_ports";

// Port keys
pub const PORT_ID: &str = "id";
pub const PORT_LABEL: &str = "label";
pub const TYPE_TAG: &str = "type_tag";
pub const DIRECTION: &str = "direction";

// Edge keys
pub const SOURCE: &str = "source";
pub const TARGET: &str = "target";

// Direction values
pub const DIR_INPUT: &str = "input";
pub const DIR_OUTPUT: &str = "output";
