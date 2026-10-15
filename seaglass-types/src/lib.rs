#![allow(clippy::module_name_repetitions)]
//! Compatibility facade for shared Seaglass model types.
//!
//! New code should prefer the narrow owner crate for the model surface it needs:
//!
//! - Durable pipeline/editor contracts: `seaglass_kernel::pipeline` and
//!   `seaglass_kernel::editor`.
//! - UI vocabulary and flow-view state: `seaglass_ui_model::{flow, keybindings,
//!   notifications, ui_actions}`.
//! - Registry metadata and parameter schemas: `seaglass_registry_model`.
//! - Polars-backed DataFrame helpers and conversions:
//!   `seaglass_dataframe_model::{dataframe_conversions, dataframe_helpers,
//!   shared_df, table_operations}`.
//! - Data I/O format facts: `seaglass_data_io::formats::CsvDelimiter`.
//! - Validation query dependency extraction:
//!   `seaglass_kernel::validation::extract_where_clause_columns`.
//!
//! Existing imports through `seaglass_types::{pipeline, flow, registry,
//! dataframe_conversions, csv_delimiter, shared_df, table_operations}` remain
//! available while downstream crates migrate in batches.

#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::underscore_in_module_filename,
        tigerstyle::excessive_file_length,
        tigerstyle::path_segment_repetition,
        tigerstyle::function_length,
        tigerstyle::too_many_parameters,
        tigerstyle::assertion_density,
        tigerstyle::renamed_imports,
        tigerstyle::unbounded_collection_growth,
        tigerstyle::ambiguous_params,
        tigerstyle::numeric_units,
        tigerstyle::borrowed_argument_types,
        tigerstyle::fallible_int_fallback,
        tigerstyle::sentinel_fallback,
        tigerstyle::catch_all_on_enum,
        tigerstyle::no_panic,
        tigerstyle::usize_in_public_api,
        tigerstyle::bool_naming,
        tigerstyle::multi_lock_ordering,
        tigerstyle::raw_arithmetic_overflow,
        reason = "legacy seaglass-types compatibility facade has broad pre-existing model debt tracked for owner-crate migration"
    )
)]

pub mod agent_context;
#[path = "cache/config.rs"]
mod browser_store;
pub mod cache_config {
    pub use super::browser_store::*;
}
#[path = "common/errors.rs"]
mod shared_failures;
pub mod common_errors {
    pub use super::shared_failures::*;
}
#[path = "csv/delimiter.rs"]
mod separated_values;
pub mod csv_delimiter {
    pub use super::separated_values::*;
}
#[path = "dataframe/conversions.rs"]
pub mod dataframe_conversions;
#[path = "debug.rs"]
mod diagnostics;
pub mod debug {
    pub use super::diagnostics::*;
}
pub mod errors;
pub mod flow;
#[path = "json/params.rs"]
pub mod json_params;
#[path = "mapping/schema.rs"]
mod record_shape;
pub mod mapping_schema {
    pub use super::record_shape::*;
}
#[path = "parameter/extraction.rs"]
mod metadata_inputs;
pub mod parameter_extraction {
    pub use super::metadata_inputs::*;
}
#[path = "parsed/mod.rs"]
mod encoded_values;
pub mod parsed {
    pub use super::encoded_values::*;
}
#[path = "pipeline/mod.rs"]
mod workflow_model;
pub mod pipeline {
    pub use super::workflow_model::*;
}
#[path = "regex/cache.rs"]
mod compiled_patterns;
#[path = "plugin/limits.rs"]
pub mod plugin_limits;
pub mod regex_cache {
    pub use super::compiled_patterns::*;
}
#[path = "regex/utils.rs"]
mod matcher_tools;
pub mod regex_utils {
    pub use super::matcher_tools::*;
}
#[path = "failure/common.rs"]
mod backend_failures;
pub mod registry;
#[path = "text/tools.rs"]
mod text_tools;
pub mod service_errors {
    pub use super::backend_failures::*;
}
pub mod string_utils {
    pub use super::text_tools::*;
}
#[path = "transformation/contracts.rs"]
mod operation_contracts;
pub mod transformation_contracts {
    pub use super::operation_contracts::*;
}
#[path = "transformation/parsing.rs"]
mod operation_decode;
pub mod transformation_parsing {
    pub use super::operation_decode::*;
}
#[path = "validation.rs"]
mod rule_choice;
pub mod validate;
pub mod validation {
    pub use super::rule_choice::*;
}

pub use seaglass_dataframe_model::{dataframe_helpers, shared_df, table_operations};
pub use seaglass_ui_model::Severity;
pub use seaglass_ui_model::{history, keybindings, notifications, severity, ui_actions};

/// Durable pipeline and editor domain model owner module.
pub mod pipeline_owner {
    pub use crate::pipeline::*;
}

/// UI flow state owner module.
pub mod flow_owner {
    pub use crate::flow::*;
    pub use seaglass_ui_model::{
        history, keybindings, notifications, severity, ui_actions, Severity,
    };
}

/// Registry metadata owner module.
pub mod registry_owner {
    pub use crate::registry::*;
}

/// DataFrame compatibility owner module.
pub mod dataframe_owner {
    pub use seaglass_dataframe_model::{dataframe_helpers, shared_df, table_operations};
}

/// Data I/O format owner module.
pub mod data_io_owner {
    pub use seaglass_data_io::formats::CsvDelimiter;
}

/// Parsed value wrapper owner module.
pub mod parsed_owner {
    pub use crate::parsed::*;
}

/// Mapping/document DTO owner module.
pub mod mapping_owner {
    pub use crate::mapping_schema::*;
}

/// Validation fact owner module.
pub mod validation_owner {
    pub use crate::validate::*;
    pub use crate::validation::*;
}

#[cfg(test)]
mod owner_module_tests {
    use super::{csv_delimiter, data_io_owner, pipeline as facade_pipeline, string_utils};
    use seaglass_kernel::{pipeline as kernel_pipeline, validation as kernel_validation};

    const COMMA_DELIMITER: &str = ",";
    const INVALID_DELIMITER: &str = "bad-delimiter";
    const VALID_NODE_SOURCE: &str = "node_valid";
    const INVALID_NODE_SOURCE: &str = "legacy";
    const WHERE_CLAUSE: &str = "amount > 10 AND status != 'ok'";
    const AMOUNT_COLUMN: &str = "amount";
    const STATUS_COLUMN: &str = "status";

    #[test]
    fn data_io_owner_accepts_supported_csv_delimiter() {
        let owner = data_io_owner::CsvDelimiter::from_string_common(COMMA_DELIMITER)
            .expect("comma delimiter should parse through owner path");
        let compatibility = csv_delimiter::CsvDelimiter::from_string_common(COMMA_DELIMITER)
            .expect("comma delimiter should parse through compatibility path");

        assert_eq!(owner, data_io_owner::CsvDelimiter::Comma);
        assert_eq!(owner, compatibility);
    }

    #[test]
    fn data_io_owner_rejects_unsupported_csv_delimiter() {
        let result = data_io_owner::CsvDelimiter::from_string_common(INVALID_DELIMITER);

        assert!(result.is_err());
    }

    #[test]
    fn pipeline_owner_input_source_matches_facade_for_valid_node_refs() {
        let owner = kernel_pipeline::InputSource::from_string(VALID_NODE_SOURCE);
        let compatibility = facade_pipeline::InputSource::from_string(VALID_NODE_SOURCE);

        assert_eq!(owner, compatibility);
        assert!(owner.is_valid_node_ref());
        assert!(compatibility.is_valid_node_ref());
    }

    #[test]
    fn pipeline_owner_input_source_rejects_invalid_node_refs_like_facade() {
        let owner = kernel_pipeline::InputSource::from_string(INVALID_NODE_SOURCE);
        let compatibility = facade_pipeline::InputSource::from_string(INVALID_NODE_SOURCE);

        assert_eq!(owner, compatibility);
        assert!(!owner.is_valid_node_ref());
        assert!(!compatibility.is_valid_node_ref());
    }

    #[test]
    fn string_utils_where_clause_extractor_matches_validation_owner() {
        let owner = kernel_validation::extract_where_clause_columns(WHERE_CLAUSE);
        let compatibility = string_utils::extract_where_clause_columns(WHERE_CLAUSE);

        assert_eq!(owner.len(), compatibility.len());
        assert!(compatibility.contains(AMOUNT_COLUMN));
        assert!(compatibility.contains(STATUS_COLUMN));
        for column in owner {
            assert!(compatibility.contains(&column));
        }
    }
}
