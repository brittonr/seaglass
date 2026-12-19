//! Schema re-exports for internal convenience.
//!
//! Pipeline code uses `crate::schema::*` to access the pipeline model,
//! kernel editor position, and runtime cache types.

pub use seaglass_kernel::editor::Position;
pub use seaglass_kernel::pipeline::config::IoConfig;
pub use seaglass_pipeline_runtime_state::{
    CacheHashes, NodeRuntimeCacheState, NodeRuntimeStateError,
};
pub use seaglass_types::errors::SchemaError;
pub use seaglass_types::pipeline::config::{ExecutionConfig, Metadata, ValidationConfig};
pub use seaglass_types::pipeline::execution_state::NodeExecutionState;
pub use seaglass_types::pipeline::node::Node;
pub use seaglass_types::pipeline::pipeline::Pipeline;
pub use seaglass_types::pipeline::transformation::{OutputMode, Transformation};
