#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Validation services for Seaglass pipelines.
//!
//! This crate is a compatibility facade. New code should import directly from:
//! - `seaglass-validation-core` for rules, execution, reports, templates
//! - `seaglass-validation-document` for Automerge-backed storage
//! - `seaglass-validation-io` for import/export and format converters
//! - `seaglass-validation-viewmodel` for display and UI state

mod polarsengine;

pub mod advanced {
    pub use crate::polarsengine::AdvancedValidationEngine;
    pub use seaglass_validation_core::advanced::*;
    pub use seaglass_validation_polars::PolarsCrossPipelineValidator as CrossPipelineValidator;
    pub use seaglass_validation_polars::{ExpressionEvaluator, StatisticalAnalyzer};

    pub mod cross_pipeline {
        pub use seaglass_validation_core::advanced::CrossPipelineValidationType;
        pub use seaglass_validation_polars::{
            PipelineComparison, PolarsCrossPipelineValidator as CrossPipelineValidator,
        };
    }

    pub mod engine {
        pub use crate::polarsengine::AdvancedValidationEngine;
    }

    pub mod expression_bridge {
        pub use seaglass_validation_core::advanced::expression_bridge::*;
    }

    pub mod expression_evaluator {
        pub use seaglass_validation_polars::formula::MAX_VALIDATION_EXPRESSION_DEPTH;
        pub use seaglass_validation_polars::ExpressionEvaluator;
    }

    pub mod results {
        pub use seaglass_validation_core::advanced::results::*;
    }

    pub mod rules {
        pub use seaglass_validation_core::advanced::rules::*;
    }

    pub mod statistical {
        pub use seaglass_validation_core::advanced::{StatisticalBounds, StatisticalMetrics};
        pub use seaglass_validation_polars::StatisticalAnalyzer;
    }

    pub mod validation_types {
        pub use seaglass_validation_core::advanced::validation_types::*;
    }
}
#[path = "bulk_operations/mod.rs"]
pub mod batch;
pub mod bulk_operations {
    pub use super::batch::*;
}
#[path = "rule_collection/mod.rs"]
pub mod catalog;
pub mod rule_collection {
    pub use super::catalog::*;
}
#[path = "validation/mod.rs"]
pub mod checks;
#[path = "rule_export/mod.rs"]
pub mod exchange;
pub mod rule_export {
    pub use super::exchange::*;
}
pub(crate) mod time;
pub mod validation {
    pub use super::checks::*;
}

// Re-export split crates for gradual migration.
// Owner modules are the preferred import seams; short module names remain
// compatibility aliases for legacy callers.
pub mod core_owner {
    pub use seaglass_validation_core::*;
}

pub mod document_owner {
    pub use seaglass_validation_document::*;
}

pub mod io_owner {
    pub use seaglass_validation_io::*;
}

pub mod core {
    pub use super::core_owner::*;
}

pub mod document {
    pub use super::document_owner::*;
}

pub mod io {
    pub use super::io_owner::*;
}
