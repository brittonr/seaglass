#[cfg(test)]
mod tests {
    use super::*;
    const CUSTOM_TRANSFORM: &str = "CustomPlugin";
    const INVALID_INDEX: &str = "not-an-int";
    const LOWER_FUNCTION: &str = "lower";
    const RENAME_FUNCTION: &str = "rename";
    const SOURCE_FIELD: &str = "source";
    const TARGET_FIELD: &str = "target";

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
    fn stdlib_mapping_fact(mapping: serde_json::Value) -> MappingCall {
        match classify_mapping_record(&mapping) {
            MappingClassification::Stdlib(call) => call,
            MappingClassification::Fallback(reason) => {
                assert!(false, "expected stdlib mapping fact, got fallback: {reason:?}");
                std::process::abort();
            }
        }
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "closed policy enum must force compile-time semantics for new variants"))]
    fn mapping_fallback_reason(mapping: serde_json::Value) -> MappingFallbackReason {
        match classify_mapping_record(&mapping) {
            MappingClassification::Stdlib(call) => {
                assert!(false, "expected fallback mapping fact, got stdlib: {call:?}");
                std::process::abort();
            }
            MappingClassification::Fallback(reason) => reason,
        }
    }

    #[test]
    fn mapping_classifier_returns_stdlib_fact_for_rename() {
        let mapping = serde_json::json!({
            "source_field": SOURCE_FIELD,
            "target_field": TARGET_FIELD,
            "transformation_type": RENAME_COLUMN_TRANSFORM,
        });

        let call = stdlib_mapping_fact(mapping);

        assert_eq!(call.source_field, SOURCE_FIELD);
        assert_eq!(call.target_field, TARGET_FIELD);
        assert_eq!(call.call.fn_name, RENAME_FUNCTION);
        assert!(call.call.args.is_empty());
    }

    #[test]
    fn mapping_classifier_reports_unknown_transform_without_rendering() {
        let mapping = serde_json::json!({
            "source_field": SOURCE_FIELD,
            "target_field": TARGET_FIELD,
            "transformation_type": CUSTOM_TRANSFORM,
        });

        let reason = mapping_fallback_reason(mapping);

        assert_eq!(reason, MappingFallbackReason::UnknownTransformation);
    }

    #[test]
    fn mapping_classifier_reports_invalid_argument_without_rendering() {
        let mapping = serde_json::json!({
            "source_field": SOURCE_FIELD,
            "target_field": TARGET_FIELD,
            "transformation_type": "Split",
            "params": { "delimiter": " ", "index": INVALID_INDEX },
        });

        let reason = mapping_fallback_reason(mapping);

        assert_eq!(reason, MappingFallbackReason::MissingOrInvalidArgument);
    }

    #[test]
    fn mapping_emitter_escapes_fixed_fields_from_fact() {
        let call = MappingCall {
            source_field: "old\"name".to_string(),
            target_field: "new\\name".to_string(),
            call: StdlibCall {
                fn_name: LOWER_FUNCTION,
                args: vec![],
            },
        };
        let mut output = String::new();

        emit_mapping_stdlib_call(&mut output, &call);

        assert_eq!(output, "M.lower \"old\\\"name\" \"new\\\\name\"");
    }

    #[test]
    fn mapping_domain_guard_keeps_classifier_and_emitter_split() {
        let source = concat!(
            include_str!("first.rs"),
            include_str!("second.rs"),
            include_str!("third.rs"),
            include_str!("fourth.rs"),
            include_str!("fifth.rs")
        );
        let analysis_struct = ["struct ", "MappingAnalysis"].concat();
        let classifier_fn = ["fn ", "classify_mapping_record"].concat();
        let emitter_fn = ["fn ", "emit_mapping_stdlib_call"].concat();
        let old_mixed_helper = ["fn ", "mapping_to_stdlib_call("].concat();

        assert!(source.contains(&analysis_struct));
        assert!(source.contains(&classifier_fn));
        assert!(source.contains(&emitter_fn));
        assert!(!source.contains(&old_mixed_helper));
    }
}
