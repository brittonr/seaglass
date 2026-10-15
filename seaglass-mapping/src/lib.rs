#![allow(clippy::module_name_repetitions)]
//! Field-to-field data mapping engine for Seaglass.
//!
//! Parses mapping documents, generates Polars transformations,
//! and executes field-level data transformations between schemas.

#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

pub mod bridge;
pub mod executor;
pub mod parser;
pub mod preserves;
pub mod transform_generator;

pub mod bridge_owner {
    pub use crate::bridge::{
        generic_export_owner, mapping_conversion_owner, nickel_export_owner,
        validation_export_owner,
    };
}

pub mod parser_owner {
    pub use crate::parser::MappingParser;
}

pub mod runtime_adapter_owner {
    pub use crate::executor::MappingExecutor;
}

// Re-export main types for convenience
pub use executor::MappingExecutor;
pub use parser::MappingParser;
pub use preserves::{
    decode_mapping_document_preserves, encode_mapping_document_preserves,
    validate_mapping_document_schema,
};
pub use transform_generator::{TransformGenerator, TransformGeneratorError};

// Re-export the currently owned mapping schema surface explicitly.
pub use seaglass_types::mapping_schema::DataEndpoint;
pub use seaglass_types::mapping_schema::DataFormat;
pub use seaglass_types::mapping_schema::ErrorHandling;
pub use seaglass_types::mapping_schema::FieldMapping;
pub use seaglass_types::mapping_schema::FieldReference;
pub use seaglass_types::mapping_schema::MappingCheckType;
pub use seaglass_types::mapping_schema::MappingDocument;
pub use seaglass_types::mapping_schema::MappingDocumentBuilder;
pub use seaglass_types::mapping_schema::MappingJsonMap;
pub use seaglass_types::mapping_schema::MappingMetadata;
pub use seaglass_types::mapping_schema::SchemaBuilderError;
pub use seaglass_types::mapping_schema::ValidationConfig;
pub use seaglass_types::mapping_schema::ValidationRule;
pub use seaglass_types::mapping_schema::json_params_to_string;
