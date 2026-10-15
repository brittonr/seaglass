//! Data channel for dioxus-radio communication
//!
//! Functional core: pure channel type definitions.
//! Maps to seaglass_viewmodel::events::StateEvent for framework-agnostic code.
use crate::commands::CommandHistory;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;
use seaglass_viewmodel::events::StateEvent;

/// Data channels for radio communication
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum DataChannel {
    #[default]
    NodeCreated,
    NodeRemoved,
    NodeUpdated,
    NodeSelectionChanged,
    TransformationAdded,
    TransformationRemoved,
    TransformationUpdated,
    ExecutionComplete,
    ExecutionError,
    AppHistory,
    DropZone,
}

// Implement RadioChannel traits for DataChannel
impl RadioChannel<Pipeline> for DataChannel {}
impl RadioChannel<CommandHistory> for DataChannel {}

/// Convert from framework-agnostic StateEvent to DataChannel.
impl From<StateEvent> for DataChannel {
    fn from(event: StateEvent) -> Self {
        match event {
            StateEvent::NodeCreated => DataChannel::NodeCreated,
            StateEvent::NodeRemoved => DataChannel::NodeRemoved,
            StateEvent::NodeUpdated => DataChannel::NodeUpdated,
            StateEvent::NodeSelectionChanged => DataChannel::NodeSelectionChanged,
            StateEvent::TransformationAdded => DataChannel::TransformationAdded,
            StateEvent::TransformationRemoved => DataChannel::TransformationRemoved,
            StateEvent::TransformationUpdated => DataChannel::TransformationUpdated,
            StateEvent::ExecutionComplete => DataChannel::ExecutionComplete,
            StateEvent::ExecutionError => DataChannel::ExecutionError,
            StateEvent::AppHistory => DataChannel::AppHistory,
            StateEvent::DropZone => DataChannel::DropZone,
        }
    }
}
