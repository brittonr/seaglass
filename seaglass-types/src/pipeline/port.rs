//! Typed port model for pipeline node connections.
//!
//! Pure port and compatibility types now live in `seaglass-kernel`.
//! Re-export them here so existing shell/runtime callers keep the same paths.

pub use seaglass_kernel::editor::{
    default_compatibility, seaglass_compatibility, CompatibilityCheck, CompatibilityFn, Port,
    PortDirection, PortId, PortSpec,
};
