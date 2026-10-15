//! Mapping schema document — Automerge wrapper for field mapping definitions.

pub(crate) mod boundary;
pub mod document;
pub mod reader;
pub mod schema;
pub(crate) mod storage;
pub mod writer;

pub mod hydrate {
    pub use super::writer::*;
}
pub mod materialize {
    pub use super::reader::*;
}

pub mod validation_owner {
    pub use super::boundary::{
        mapping_document_facts, plan_add_mapping, plan_remove_mapping, validate_endpoint_request,
        validate_mapping_request, validate_metadata_update_request, validate_stored_mapping_value,
        EndpointValidationRequest, MappingAdditionPlan, MappingDocumentFacts, MappingEndpointKind,
        MappingRemovalPlan, MappingValidationRequest, MappingValidationSubject,
        MetadataUpdateRequest, MAX_MAPPINGS,
    };
}

pub use document::MappingSchemaDocument;

#[cfg(test)]
mod owner_export_tests {
    use super::*;

    const SOURCE_SUBJECT: &str = "source";

    #[test]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::path_segment_repetition,
            reason = "compatibility API preserves the established domain-qualified public name"
        )
    )]
    fn validation_owner_accepts_valid_endpoint_schema() {
        let endpoint = serde_json::json!({
            "format": "csv",
            "schema": "mapping.schema.json",
            "options": { "header": true },
        });

        validation_owner::validate_endpoint_request(validation_owner::EndpointValidationRequest {
            value: &endpoint,
            subject: SOURCE_SUBJECT,
        })
        .expect("valid mapping endpoint should pass through owner path");
    }

    #[test]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::path_segment_repetition,
            reason = "compatibility API preserves the established domain-qualified public name"
        )
    )]
    fn validation_owner_rejects_malformed_endpoint_options() {
        let endpoint = serde_json::json!({ "format": "csv", "options": "header=true" });

        let error = validation_owner::validate_endpoint_request(
            validation_owner::EndpointValidationRequest {
                value: &endpoint,
                subject: SOURCE_SUBJECT,
            },
        )
        .expect_err("malformed endpoint options must fail closed");

        assert!(error.to_string().contains("mapping source options"));
    }
}
