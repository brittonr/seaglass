#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        tigerstyle::assertion_density,
        tigerstyle::numeric_units,
        tigerstyle::raw_arithmetic_overflow,
        reason = "validation viewmodel preserves existing public frontend API during split; targeted cleanup follows separately"
    )
)]

//! Validation-specific viewmodel helpers for Seaglass frontends.
//!
//! This crate owns validation editor, form, result, summary, export, and service
//! type boundaries separately from generic command/display viewmodels.

pub mod schema_compatibility_display;
pub mod validation_collection_ports;
pub mod validation_display;
pub mod validation_editor_logic;
pub mod validation_editor_models;
pub mod validation_export_logic;
pub mod validation_form_logic;
pub mod validation_results_logic;
pub mod validation_service_types;
pub mod validation_status_model;
pub mod validation_summary;

/// Editor feature owner module.
pub mod editor_owner {
    pub use crate::validation_editor_logic::*;
    pub use crate::validation_editor_models::*;
    pub use crate::validation_form_logic::*;
}

/// Display feature owner module.
pub mod display_owner {
    pub use crate::schema_compatibility_display::*;
    pub use crate::validation_display::*;
    pub use crate::validation_results_logic::*;
}

/// Status feature owner module.
pub mod status_owner {
    pub use crate::validation_status_model::*;
}

/// Collection feature owner module.
pub mod collection_owner {
    pub use crate::validation_collection_ports::*;
}

/// Export feature owner module.
pub mod export_owner {
    pub use crate::validation_export_logic::*;
}

/// Service/adapter compatibility owner module.
pub mod service_owner {
    pub use crate::validation_service_types::*;
}

mod numeric_casts;

#[cfg(test)]
mod owner_module_tests {
    use super::status_owner;

    const WARNING_COUNT: usize = 1;

    #[test]
    fn status_owner_module_accepts_warning_counts() {
        let counts = status_owner::Counts {
            errors: 0,
            warnings: WARNING_COUNT,
        };

        assert!(status_owner::should_render_pipeline(counts));
    }

    #[test]
    fn status_owner_module_rejects_empty_counts() {
        let counts = status_owner::Counts {
            errors: 0,
            warnings: 0,
        };

        assert!(!status_owner::should_render_pipeline(counts));
    }
}
