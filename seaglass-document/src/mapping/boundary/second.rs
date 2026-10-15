#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_MAPPING_INDEX: u32 = 0;
    const SECOND_MAPPING_INDEX: u32 = 1;
    const SECOND_MAPPING_STORED_INDEX: usize = 1;
    const TWO_MAPPINGS: u32 = 2;
    const SOURCE_SUBJECT: &str = "source";
    const VALID_TARGET_FIELD: &str = "id";
    const FIRST_PARAM_VALUE: &str = "first";
    const SECOND_PARAM_VALUE: &str = "second";
    const CANONICAL_MAPPING_JSON: &str =
        r#"{"params":{"a":"first","b":"second"},"target_field":"id"}"#;

    #[test]
    fn endpoint_request_accepts_object_options() {
        let endpoint = serde_json::json!({
            "format": "csv",
            "schema": "schema.json",
            "options": { "header": true }
        });

        validate_endpoint_request(EndpointValidationRequest {
            value: &endpoint,
            subject: SOURCE_SUBJECT,
        })
        .expect("valid endpoint should pass");
    }

    #[test]
    fn endpoint_request_rejects_malformed_options() {
        let endpoint = serde_json::json!({ "format": "csv", "options": "header=true" });

        let error = validate_endpoint_request(EndpointValidationRequest {
            value: &endpoint,
            subject: SOURCE_SUBJECT,
        })
        .expect_err("non-object endpoint options should fail");

        assert!(error.to_string().contains("mapping source options"));
    }

    #[test]
    fn metadata_update_rejects_empty_name() {
        let error = validate_metadata_update_request(MetadataUpdateRequest {
            name: Some(""),
            version: None,
            description: None,
            author: None,
        })
        .expect_err("empty metadata names should fail");

        assert!(error
            .to_string()
            .contains("mapping metadata name must not be empty"));
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
    fn indexed_mapping_request_uses_hydration_error_subject() {
        let mapping = serde_json::json!({ "target_field": "" });

        let error = validate_mapping_request(MappingValidationRequest {
            value: &mapping,
            subject: MappingValidationSubject::HydrationIndex(FIRST_MAPPING_INDEX),
        })
        .expect_err("empty target field should fail");

        assert!(error
            .to_string()
            .contains("mapping 0 target_field must not be empty"));
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
    fn mutation_mapping_request_uses_mutation_error_subject() {
        let mapping = serde_json::json!({ "source_field": "id" });

        let error = validate_mapping_request(MappingValidationRequest {
            value: &mapping,
            subject: MappingValidationSubject::Mutation,
        })
        .expect_err("missing target field should fail");

        assert!(error
            .to_string()
            .contains("mapping target_field must be a string"));
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
    fn add_mapping_plan_accepts_valid_mapping_under_capacity() {
        let snapshot = serde_json::json!({ "mappings": [] });
        let mapping = serde_json::json!({
            "target_field": VALID_TARGET_FIELD,
            "params": { "b": SECOND_PARAM_VALUE, "a": FIRST_PARAM_VALUE }
        });

        let plan = plan_add_mapping(&snapshot, &mapping).expect("valid mapping should plan");
        let serialized = match serde_json::to_string(&plan.canonical_mapping) {
            Ok(value) => value,
            Err(error) => panic!("serialize canonical mapping: {error}"),
        };

        assert_eq!(plan.target_field.as_deref(), Some(VALID_TARGET_FIELD));
        assert_eq!(serialized, CANONICAL_MAPPING_JSON);
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
    fn add_mapping_plan_rejects_capacity_boundary() {
        let reserved_mapping_entries = usize::try_from(MAX_MAPPINGS)
            .expect("maximum mapping count must fit the storage index boundary");
        let mut mappings = Vec::with_capacity(reserved_mapping_entries);
        for index in 0..MAX_MAPPINGS {
            mappings.push(serde_json::json!({ "target_field": format!("target_{index}") }));
        }
        let snapshot = serde_json::json!({ "mappings": mappings });
        let mapping = serde_json::json!({ "target_field": VALID_TARGET_FIELD });

        let error = plan_add_mapping(&snapshot, &mapping)
            .expect_err("full mapping document should reject add plan");

        assert!(error.to_string().contains("maximum mappings reached"));
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
    fn remove_mapping_plan_accepts_valid_index() {
        let snapshot = serde_json::json!({
            "mappings": [
                { "target_field": "first" },
                { "target_field": "second" }
            ]
        });

        let plan = plan_remove_mapping(&snapshot, SECOND_MAPPING_INDEX)
            .expect("in-bounds remove should plan");

        assert_eq!(plan.stored_index, SECOND_MAPPING_STORED_INDEX);
        assert_eq!(plan.mapping_count, TWO_MAPPINGS);
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
    fn remove_mapping_plan_rejects_out_of_bounds_index() {
        let snapshot = serde_json::json!({ "mappings": [] });

        let error = plan_remove_mapping(&snapshot, SECOND_MAPPING_INDEX)
            .expect_err("out-of-bounds remove should fail");

        assert!(error.to_string().contains("Index out of bounds"));
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
    fn stored_mapping_value_accepts_valid_mapping() {
        let mapping = serde_json::json!({ "target_field": VALID_TARGET_FIELD });

        validate_stored_mapping_value(FIRST_MAPPING_INDEX, &mapping)
            .expect("stored mapping with target field should pass");
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
    fn stored_mapping_value_rejects_missing_target_field() {
        let mapping = serde_json::json!({ "source_field": "id" });

        let error = validate_stored_mapping_value(FIRST_MAPPING_INDEX, &mapping)
            .expect_err("stored mapping without target field should fail");

        assert!(error
            .to_string()
            .contains("mapping at index 0 target_field must be a string"));
    }
}
