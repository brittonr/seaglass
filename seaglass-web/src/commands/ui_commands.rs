//! Web-specific UI commands — re-exports from viewmodel.
//!
//! Layout commands (SplitZone, RemoveZone, etc.) were deleted as dead code.
//! Pipeline-operating UI commands live in seaglass_viewmodel::commands::ui_commands.

pub use seaglass_viewmodel::commands::ui_commands::{
    UpdateNodePositionFallbackCommand, UpdateTransformationOutputModeCommand,
};
