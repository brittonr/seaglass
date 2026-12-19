#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(clippy::module_name_repetitions)]
//! Framework-agnostic UI logic for Seaglass.
//!
//! This crate contains viewmodel logic shared between frontends
//! (Dioxus web, Ratatui terminal, etc.) with zero framework dependencies.
//! It sits between the core domain (seaglass-core, seaglass-pipeline)
//! and the rendering layer (seaglass-web, future seaglass-tui).

pub mod adapters;
pub mod agent_host;
pub mod agent_observation;
pub mod command_registry;
pub mod commands;
pub mod display;
pub mod document_state_access;
pub mod events;
pub mod file_import;
pub mod interaction;
pub mod keybinding_resolver;
pub mod notifications;
pub(crate) mod numeric_casts;
pub mod ports;
mod workbench;
pub mod preview {
    pub use crate::workbench::*;
}
/// Ephemeral presence and chart cross-filter viewmodel surface.
pub mod collab {
    pub use crate::workbench::{
        PresenceCursor, PresenceRegistry, PresenceWindow, StudioChartCrossFilterState,
        DEFAULT_MAX_PRESENCE_PEERS, DEFAULT_PRESENCE_TTL_MS, HARD_MAX_PRESENCE_PEERS,
    };
}
pub mod state_access;
pub mod transformation_shell;

/// Command feature owner module.
pub mod command_owner {
    pub use crate::command_registry::*;
    pub use crate::commands::*;
    pub use seaglass_command_model as command_model;
}

/// Display feature owner module.
pub mod display_owner {
    pub use crate::display::*;
}

/// Data-file import owner boundary for command-ready materialization intents.
pub mod file_import_owner {
    pub use crate::file_import::*;
}

/// Validation viewmodel feature owner module.
pub mod validation_owner {
    pub use crate::display::{
        validation_display, validation_editor_logic, validation_editor_models,
        validation_export_logic, validation_form_logic, validation_results_logic,
        validation_service_types, validation_summary,
    };
}

/// Runtime/document adapter owner module.
pub mod adapter_owner {
    pub use crate::adapters::sql_expression as adapter_sql_expression;
    pub use crate::adapters::{agent_artifacts, transformation_registry};
    pub use crate::document_state_access::*;
    pub use crate::ports::sql_expression as port_sql_expression;
    pub use crate::ports::{agent_artifact_queries, transformation_factory};
    pub use crate::state_access::*;
    pub use crate::transformation_shell::*;
}

/// Docking and layout display bridge owner module.
pub mod layout_owner {
    pub use crate::display::docking_display::*;
    pub use crate::interaction::*;
}

/// Agent-facing viewmodel owner module.
///
/// Mutating host adapters remain shell-owned here. Deterministic command planning
/// for migrated agent command families lives in `seaglass-agent-session` and is
/// consumed by `agent_host` before command history/state effects are applied.
pub mod agent_owner {
    pub use crate::agent_host::*;
    pub use crate::agent_observation::*;
    pub use crate::preview::*;
}

#[cfg(test)]
mod owner_module_tests {
    use super::adapter_owner;

    const VALID_KIND: &str = "UpperCase";

    #[test]
    fn adapter_owner_accepts_valid_metadata_lookup() {
        let request = adapter_owner::prepare_metadata_lookup(VALID_KIND)
            .expect("valid transformation kind should build a lookup request");

        assert_eq!(request.type_name(), VALID_KIND);
    }

    #[test]
    fn adapter_owner_rejects_empty_transformation_kind() {
        let error = adapter_owner::prepare_metadata_lookup("  ")
            .expect_err("empty transformation kind should be rejected");

        assert_eq!(
            error,
            adapter_owner::TransformationShellError::EmptyTransformationKind,
        );
    }
}
