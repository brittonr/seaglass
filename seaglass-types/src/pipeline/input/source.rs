//! Type-safe input source representation for pipeline nodes.
//!
//! Input-source variants and legacy scalar parsing are owned by `seaglass-kernel`.
//! Runtime wrappers use this re-export of the validated durable type.

pub use seaglass_kernel::pipeline::input::InputSource;

