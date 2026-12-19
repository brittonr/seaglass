#[cfg(test)]
mod multi_endpoint_and_transform_tests {
    use super::*;

    #[test]
    fn io_config_roundtrips_named_source_and_sink_endpoints_and_preserves_v1_json() {
        let single: IoConfig = serde_json::from_str(
            r#"{"source_endpoint":{"provider":"p","endpoint":"read"},"sink_endpoint":{"provider":"p","endpoint":"write"}}"#,
        )
        .expect("single endpoint config parses");
        let serialized_single = serde_json::to_string(&single).expect("serialize single");
        assert!(!serialized_single.contains("source_endpoints"));
        assert!(!serialized_single.contains("sink_endpoints"));

        let multi: IoConfig = serde_json::from_str(
            r#"{
                "source_endpoint":{"provider":"p-main","endpoint":"read_primary"},
                "source_endpoints":{
                    "lookup_cost_centers":{"provider":"p-ref","endpoint":"read_lookup","params":{"limit":50,"strict":true}}
                },
                "sink_endpoints":{
                    "primary_stage":{"provider":"p-sink","endpoint":"stage_a"},
                    "audit_stage":{"provider":"p-sink","endpoint":"stage_b","params":{"dry_run":true}}
                }
            }"#,
        )
        .expect("multi-endpoint config parses");
        assert_eq!(
            multi.source_endpoint().expect("primary").provider(),
            "p-main"
        );
        assert_eq!(multi.source_endpoints().len(), 1);
        assert_eq!(
            multi.source_endpoints()["lookup_cost_centers"].params()["limit"],
            "50"
        );
        assert_eq!(multi.sink_endpoints().len(), 2);

        let roundtrip: IoConfig =
            serde_json::from_str(&serde_json::to_string(&multi).expect("serialize multi"))
                .expect("roundtrip multi");
        assert_eq!(roundtrip, multi);
    }

    #[test]
    fn io_config_rejects_inline_credentials_and_bad_aliases_in_endpoint_maps() {
        for bad_json in [
            r#"{"source_endpoints":{"":{"provider":"p","endpoint":"e"}}}"#,
            r#"{"source_endpoints":{"bad alias":{"provider":"p","endpoint":"e"}}}"#,
            r#"{"source_endpoints":{"api_token":{"provider":"p","endpoint":"e"}}}"#,
            r#"{"sink_endpoints":{"out":{"provider":"p","endpoint":"e","params":{"password":"secret"}}}}"#,
        ] {
            assert!(
                serde_json::from_str::<IoConfig>(bad_json).is_err(),
                "expected invalid endpoint map to fail closed: {bad_json}"
            );
        }
    }

    #[test]
    fn provider_transform_spec_parses_typed_scalars_and_rejects_inline_credentials() {
        let step: TransformationSpec = serde_json::from_str(
            r#"{
                "type": "ProviderTransform",
                "column": "_row",
                "description": "Validate records",
                "params": {
                    "provider": "sample-validator",
                    "endpoint": "validate_rows",
                    "as_of": "2026-01-15",
                    "strict": true,
                    "max_errors": 25
                },
                "order": 0
            }"#,
        )
        .expect("ProviderTransform step parses");
        let parsed = step
            .provider_transform()
            .expect("valid ProviderTransform")
            .expect("Some(ProviderTransformSpec)");
        assert_eq!(parsed.provider(), "sample-validator");
        assert_eq!(parsed.endpoint(), "validate_rows");
        assert_eq!(parsed.params()["as_of"], "2026-01-15");
        assert_eq!(parsed.params()["strict"], "true");
        assert_eq!(parsed.params()["max_errors"], "25");
        assert!(!parsed.params().contains_key("provider"));
        assert!(!parsed.params().contains_key("endpoint"));

        let bad_step: TransformationSpec = serde_json::from_str(
            r#"{
                "type": "ProviderTransform",
                "column": "_row",
                "description": "Leaked secret",
                "params": {
                    "provider": "sample-validator",
                    "endpoint": "validate_rows",
                    "api_token": "raw-secret"
                },
                "order": 0
            }"#,
        )
        .expect("raw TransformationSpec deserializes");
        assert!(bad_step.provider_transform().is_err());

        let direct: ProviderTransformSpec = serde_json::from_str(
            r#"{"provider":"sample-calc","endpoint":"eval","params":{"limit":10,"strict":false}}"#,
        )
        .expect("direct ProviderTransformSpec parses");
        assert_eq!(direct.provider(), "sample-calc");
        assert_eq!(direct.params()["limit"], "10");
        assert_eq!(direct.params()["strict"], "false");
    }
}
