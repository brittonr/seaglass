//! Framework-agnostic command pattern for undo/redo functionality.
//!
//! Commands mutate `Pipeline` state through the `StateAccess` trait
//! instead of Dioxus-specific `Radio<Pipeline, DataChannel>`.

use crate::state_access::StateAccess;

pub use seaglass_command_model::{Command, CommandError, CommandResult};

pub mod adapter_commands;
pub mod bulk_commands;
pub mod file_commands;
pub mod graph_commands;
pub mod history;
pub mod kernel_graph_adapter;
pub mod node_commands;
mod parallel_tests;
pub mod pipeline_commands;
pub mod run_pipeline_command;
pub mod shortcut_logic;
pub mod transformation_application_command;
pub mod transformation_commands;
pub mod ui_commands;
pub mod utils;
pub mod validation_commands;

/// Macro to implement common command boilerplate.
///
/// Generates `Debug` and `Command` impl for a struct that has:
/// - `execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult`
/// - `created_at: DateTime<Utc>` field
#[macro_export]
macro_rules! impl_command {
    ($name:ident, $desc:expr) => {
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($name)).finish()
            }
        }

        impl $crate::commands::Command for $name {
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }

            fn description(&self) -> String {
                $desc.to_string()
            }

            fn execute(
                &mut self,
                state: &mut dyn $crate::state_access::StateAccess,
            ) -> $crate::commands::CommandResult {
                self.execute_impl(state)
            }

            fn timestamp(&self) -> chrono::DateTime<chrono::Utc> {
                self.created_at
            }
        }
    };

    // Version with merge support
    ($name:ident, $desc:expr, merge) => {
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($name)).finish()
            }
        }

        impl $crate::commands::Command for $name {
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }

            fn description(&self) -> String {
                $desc.to_string()
            }

            fn execute(
                &mut self,
                state: &mut dyn $crate::state_access::StateAccess,
            ) -> $crate::commands::CommandResult {
                self.execute_impl(state)
            }

            fn can_merge(&self, _other: &dyn $crate::commands::Command) -> bool {
                self.can_merge_impl(_other)
            }

            fn merge(
                &mut self,
                other: Box<dyn $crate::commands::Command>,
            ) -> Result<(), Box<dyn $crate::commands::Command>> {
                self.merge_impl(other)
            }

            fn timestamp(&self) -> chrono::DateTime<chrono::Utc> {
                self.created_at
            }
        }
    };
}

/// Helper to create a command and add it to history.
pub fn execute_command(
    command: Box<dyn Command>,
    state: &mut dyn StateAccess,
    history: &mut history::CommandHistory,
) -> CommandResult {
    history.execute_command(command, state)
}
