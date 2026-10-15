//! Custom hook for consolidating pipeline radio setup boilerplate
//!
//! This hook reduces the repetitive pattern of setting up both Pipeline and CommandHistory radios
//! that is found across many components in the codebase.

use crate::commands::CommandHistory;
use crate::models::DataChannel;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;

/// A convenience tuple containing both radios commonly used together
pub type PipelineRadios = (
    Radio<Pipeline, DataChannel>,
    Radio<CommandHistory, DataChannel>,
);

/// Custom hook that returns both Pipeline and CommandHistory radios
///
/// This hook consolidates the common pattern found across 22+ components:
/// ```ignore
/// let global_radio = use_radio::<Pipeline, DataChannel>(DataChannel::NodeCreated);
/// let command_history_radio = use_radio::<CommandHistory, DataChannel>(DataChannel::NodeCreated);
/// ```
///
/// # Example
/// ```ignore
/// use crate::hooks::use_pipeline_radios;
///
/// #[component]
/// fn MyComponent() -> Element {
///     let (global_radio, command_history_radio) = use_pipeline_radios();
///     
///     // Use the radios as before
///     let pipeline_state = global_radio();
///     // ...
/// }
/// ```
///
/// # Returns
/// A tuple of (Pipeline radio, CommandHistory radio) for convenient destructuring
pub fn use_pipeline_radios() -> PipelineRadios {
    let global_radio = use_radio::<Pipeline, DataChannel>(DataChannel::NodeCreated);
    let command_history_radio = use_radio::<CommandHistory, DataChannel>(DataChannel::NodeCreated);

    (global_radio, command_history_radio)
}

/// Custom hook that returns radios subscribed to a specific channel
///
/// This allows components to subscribe to specific update channels based on their needs:
/// - `DataChannel::NodeUpdated` - For components displaying node data
/// - `DataChannel::TransformationUpdated` - For components displaying transformations
/// - `DataChannel::ExecutionComplete` - For components showing execution results
///
/// # Example
/// ```ignore
/// // Subscribe to transformation updates
/// let (global_radio, command_history_radio) = use_pipeline_radios_with_channel(DataChannel::TransformationUpdated);
/// ```
pub fn use_pipeline_radios_with_channel(channel: DataChannel) -> PipelineRadios {
    let global_radio = use_radio::<Pipeline, DataChannel>(channel);
    let command_history_radio = use_radio::<CommandHistory, DataChannel>(channel);

    (global_radio, command_history_radio)
}

/// Alternative version that returns mutable radios for components that need to modify state
///
/// Some components need mutable access to the radios for operations like:
/// - Executing commands
/// - Updating pipeline state
/// - Managing history
///
/// # Example
/// ```ignore
/// use crate::hooks::use_pipeline_radios_mut;
///
/// #[component]
/// fn MyComponent() -> Element {
///     let (mut global_radio, mut command_history_radio) = use_pipeline_radios_mut();
///     
///     // Can now mutate state
///     execute_command(command, &mut global_radio, &mut command_history_radio);
/// }
/// ```
pub fn use_pipeline_radios_mut() -> (
    Radio<Pipeline, DataChannel>,
    Radio<CommandHistory, DataChannel>,
) {
    use_pipeline_radios()
}

/// Hook for components that display node data and need updates when nodes change
///
/// Subscribes to `DataChannel::NodeCreated` to ensure re-renders when:
/// - Any pipeline state changes (the general broadcast channel)
/// - Node selection changes
/// - Node data is updated
///
/// # Example
/// ```ignore
/// // In a component that displays node data
/// let (global_radio, command_history_radio) = use_node_data_radios();
/// ```
pub fn use_node_data_radios() -> PipelineRadios {
    use_pipeline_radios_with_channel(DataChannel::NodeCreated)
}
