//! Flow canvas geometry constants.
//!
//! Shared constants for node rendering dimensions. These define the
//! world-space size of each node card and its port positions.
//! CSS styles in `pipeline-canvas.css` must match these values.

const CENTER_DIVISOR: f32 = 2.0;

/// Width of a node card in world-space pixels.
pub const NODE_WIDTH: f32 = 200.0;

/// Height of a node card in world-space pixels.
pub const NODE_HEIGHT: f32 = 80.0;

/// Horizontal offset from node top-left to input port center.
pub const INPUT_PORT_OFFSET_X: f32 = 0.0;

/// Vertical offset from node top-left to input port center.
pub const INPUT_PORT_OFFSET_Y: f32 = NODE_HEIGHT / CENTER_DIVISOR;

/// Horizontal offset from node top-left to output port center.
pub const OUTPUT_PORT_OFFSET_X: f32 = NODE_WIDTH;

/// Vertical offset from node top-left to output port center.
pub const OUTPUT_PORT_OFFSET_Y: f32 = NODE_HEIGHT / CENTER_DIVISOR;
