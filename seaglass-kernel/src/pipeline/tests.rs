#[cfg(test)]
mod tests {
    use super::{
        InputEndpoint, InputSource, IoConfig, NodeId, NodeSpec, OutputEndpoint, ParsedFileFormat,
        PipelineSpec, ProviderEndpointSpec, TransformationSpec, DEFAULT_BATCH_SIZE_ROWS, DEFAULT_DELIMITER,
        DEFAULT_LOG_LEVEL, DEFAULT_MAX_ERRORS_COUNT, DEFAULT_MAX_WARNINGS_COUNT,
        DEFAULT_MEMORY_LIMIT_MB, DEFAULT_TIMEOUT_SECS,
    };
    use alloc::{format, string::ToString};

    #[test]
    fn parameter_values_coerce_scalars_and_refuse_containers() {
        let spec = |params: &str| {
            format!(
                r#"{{"type": "Round", "column": "price", "description": "", "enabled": true, "params": {params}, "order": 0}}"#
            )
        };
        let loaded: TransformationSpec = serde_json::from_str(&spec(
            r#"{"text": "1", "int": 1, "float": 1.5, "flag": true}"#,
        ))
        .expect("scalar parameter values load as text");
        let params = loaded.params.expect("params load");
        assert_eq!(params["text"], "1");
        assert_eq!(params["int"], "1");
        assert_eq!(params["float"], "1.5");
        assert_eq!(params["flag"], "true");

        for params in [r#"{"v": null}"#, r#"{"v": [1]}"#, r#"{"v": {"a": 1}}"#] {
            let error = serde_json::from_str::<TransformationSpec>(&spec(params))
                .expect_err("a null or container parameter must be refused");
            assert!(
                error.to_string().contains(
                    "a parameter value (text, a number, or a boolean; write an array or object as a JSON string)"
                ),
                "{params}: {error}"
            );
        }
    }

    #[test]
    fn pipeline_spec_new_uses_serialization_defaults() {
        let pipeline = PipelineSpec::new(alloc::string::String::new());

        assert_eq!(pipeline.io.input_format, ParsedFileFormat::Csv);
        assert_eq!(pipeline.io.output_format, ParsedFileFormat::Csv);
        assert_eq!(pipeline.io.delimiter, DEFAULT_DELIMITER);
        assert!(pipeline.io.has_header);
        assert_eq!(pipeline.execution.batch_size_rows, DEFAULT_BATCH_SIZE_ROWS);
        assert_eq!(pipeline.execution.log_level, DEFAULT_LOG_LEVEL);
        assert_eq!(pipeline.execution.memory_limit_mb, DEFAULT_MEMORY_LIMIT_MB);
        assert_eq!(pipeline.execution.timeout_secs, DEFAULT_TIMEOUT_SECS);
        assert!(pipeline.execution.validate_input);
        assert!(pipeline.execution.validate_output);
        assert!(pipeline.validation.enabled);
        assert_eq!(
            pipeline.validation.max_errors_count,
            DEFAULT_MAX_ERRORS_COUNT
        );
        assert_eq!(
            pipeline.validation.max_warnings_count,
            DEFAULT_MAX_WARNINGS_COUNT
        );
        assert!(pipeline.validation.validate_types);
        assert!(pipeline.validation.validate_ranges);
        assert!(pipeline.validation.validate_formats);
        assert!(pipeline.validation.validate_business_rules);
        assert!(pipeline.validation.validate_references);
    }

    #[test]
    fn deserialize_legacy_original_string() {
        let parsed: InputSource =
            serde_json::from_str("\"original\"").expect("deserialize original input source");
        assert_eq!(parsed, InputSource::Original);
    }

    #[test]
    fn deserialize_display_original_string() {
        let parsed: InputSource = serde_json::from_str("\"Original\"")
            .expect("deserialize display original input source");
        assert_eq!(parsed, InputSource::Original);
    }

    #[test]
    fn deserialize_legacy_node_string() {
        let parsed: InputSource =
            serde_json::from_str("\"process\"").expect("deserialize node input source");
        assert_eq!(
            parsed,
            InputSource::Node(NodeId::try_from("process").expect("valid fixture"))
        );
    }

    #[test]
    fn deserialize_legacy_unmatched_node_string() {
        let parsed: InputSource = serde_json::from_str("\"node_3:unmatched\"")
            .expect("deserialize unmatched node input source");
        assert_eq!(
            parsed,
            InputSource::NodeUnmatched(NodeId::try_from("node_3").expect("valid fixture"))
        );
    }

    #[test]
    fn deserialize_tagged_roundtrip_payload() {
        let input = serde_json::to_string(&InputSource::Node(
            NodeId::try_from("node_9").expect("valid fixture"),
        ))
        .expect("serialize tagged node input source");
        let parsed: InputSource =
            serde_json::from_str(&input).expect("deserialize tagged node input source");
        assert_eq!(
            parsed,
            InputSource::Node(NodeId::try_from("node_9").expect("valid fixture"))
        );
    }

    #[test]
    fn node_id_rejects_blank_values_and_preserves_literal_tagged_ids() {
        for invalid in ["", " ", "\t\n"] {
            assert!(NodeId::try_from(invalid).is_err());
            assert!(
                serde_json::from_str::<NodeId>(&serde_json::to_string(invalid).unwrap()).is_err()
            );
            assert!(serde_json::from_str::<NodeSpec>(&format!(
                r#"{{"id":{},"name":"n"}}"#,
                serde_json::to_string(invalid).unwrap()
            ))
            .is_err());
            assert!(InputSource::from_string(invalid).is_err());
        }
        assert!(InputSource::from_string(":unmatched").is_err());
        for invalid in [r#"{"Node":""}"#, r#"{"NodeUnmatched":" \t"}"#] {
            assert!(serde_json::from_str::<InputSource>(invalid).is_err());
        }
        for literal in ["original", "file", "a:b", "step:unmatched", "  spaced  "] {
            let node_id = NodeId::try_from(literal).expect("nonempty literal");
            for source in [
                InputSource::Node(node_id.clone()),
                InputSource::NodeUnmatched(node_id.clone()),
            ] {
                let encoded = serde_json::to_string(&source).unwrap();
                assert_eq!(
                    serde_json::from_str::<InputSource>(&encoded).unwrap(),
                    source
                );
            }
            assert_eq!(
                serde_json::to_string(&node_id).unwrap(),
                serde_json::to_string(literal).unwrap()
            );
        }
        assert_eq!(
            InputSource::from_string("original").unwrap(),
            InputSource::Original
        );
        assert_eq!(InputSource::from_string("file").unwrap(), InputSource::File);
        assert_eq!(
            serde_json::from_str::<InputSource>(r#""Original""#).unwrap(),
            InputSource::Original
        );
        assert_eq!(
            serde_json::from_str::<InputSource>(r#""File""#).unwrap(),
            InputSource::File
        );
        assert_eq!(
            InputSource::from_string("step:unmatched").unwrap(),
            InputSource::NodeUnmatched(NodeId::try_from("step").unwrap()),
        );
    }

    #[test]
    fn reject_invalid_input_source_json_type() {
        let parsed = serde_json::from_str::<InputSource>("17");
        assert!(parsed.is_err(), "numeric input source JSON should fail");
    }
    #[test]
    fn endpoint_construction_and_deserialization_reject_inline_authority() {
        let mut safe = ProviderEndpointSpec::new(super::ProviderEndpointRequest { provider: "plugin:warehouse".into(), endpoint: "incoming".into(), params: alloc::collections::BTreeMap::from([
            ("dsn_ref".into(), "cred://postgres/source".into()),
            ("partition".into(), "today".into()),
        ]) })
        .unwrap();
        assert_eq!(safe.provider(), "plugin:warehouse");
        assert_eq!(
            safe.params()
                .get("dsn_ref")
                .map(alloc::string::String::as_str),
            Some("cred://postgres/source")
        );
        assert!(safe
            .set_param(super::ProviderParameter { key: "token_ref".into(), value: "not-opaque".into() })
            .is_err());
        assert!(!safe.params().contains_key("token_ref"));
        safe.set_param(super::ProviderParameter { key: "token_ref".into(), value: "cred://warehouse/key".into() })
            .unwrap();
        assert_eq!(
            safe.params()
                .get("token_ref")
                .map(alloc::string::String::as_str),
            Some("cred://warehouse/key")
        );
        for payload in [
            r#"{"provider":"","endpoint":"incoming"}"#,
            r#"{"provider":"plugin:warehouse","endpoint":"postgres://user:password@host/db"}"#,
            r#"{"provider":"plugin:warehouse","endpoint":"incoming","params":{"dsn_ref":"secret"}}"#,
            r#"{"provider":"plugin:warehouse","endpoint":"incoming","params":{"api.key":"secret"}}"#,
            r#"{"provider":"plugin:warehouse","endpoint":"incoming","params":{"tag":"Bearer secret"}}"#,
        ] {
            let error = serde_json::from_str::<ProviderEndpointSpec>(payload).unwrap_err();
            assert!(!error.to_string().contains("secret"));
        }
        assert!(ProviderEndpointSpec::value_contains_inline_credentials(
            "jdbc:sqlserver://host;PWD=violet-anvil"
        ));
        assert!(ProviderEndpointSpec::value_contains_inline_credentials(
            "https://host/path?pa%73sword=violet-anvil"
        ));
    }

    #[test]
    fn io_wire_choices_reject_conflicts_and_preserve_memory_and_provider_modes() {
        let memory: IoConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(memory.input, InputEndpoint::None);
        assert_eq!(memory.output, OutputEndpoint::None);
        for invalid in [
            r#"{"input_files":["a.csv"],"source_endpoint":{"provider":"p","endpoint":"e"}}"#,
            r#"{"output_file":"a.csv","sink_endpoint":{"provider":"p","endpoint":"e"}}"#,
            r#"{"input_format":"unknown"}"#,
        ] {
            assert!(
                serde_json::from_str::<IoConfig>(invalid).is_err(),
                "{invalid}"
            );
        }
        let input: IoConfig = serde_json::from_str(
            r#"{"input_files":[],"source_endpoint":{"provider":"p","endpoint":"e"},"output_file":null,"sink_endpoint":{"provider":"p","endpoint":"sink"},"input_format":"XLSX"}"#
        ).unwrap();
        assert!(matches!(input.input, InputEndpoint::Provider(_)));
        assert!(matches!(input.output, OutputEndpoint::Provider(_)));
        assert_eq!(input.input_format, ParsedFileFormat::Excel);
        let wire = serde_json::to_value(&input).unwrap();
        assert_eq!(wire["input_format"], "excel");
        assert_eq!(wire["input_files"], serde_json::json!([]));
        assert_eq!(wire["output_file"], serde_json::Value::Null);
        let reimported: IoConfig = serde_json::from_value(wire).unwrap();
        assert_eq!(reimported, input);
    }

    #[test]
    fn percent_encoded_query_keys_cannot_hide_inline_authority() {
        use super::ProviderEndpointSpec;

        for url in [
            "https://host/path?api%2Dkey=violet-anvil",
            "https://host/path?pa%73sword=violet-anvil",
            "https://host/path?access%5Fkey=violet-anvil",
        ] {
            assert!(
                ProviderEndpointSpec::value_contains_inline_credentials(url),
                "{url}"
            );
        }
        assert!(!ProviderEndpointSpec::value_contains_inline_credentials(
            "https://host/path?partition%5Fname=today"
        ));
    }

    #[test]
    fn embedded_uri_authorities_reject_userinfo_without_rejecting_harmless_values() {
        for value in [
            "https://alice:violet-anvil@api.example/data",
            "https://api.example/fetch?url=https://alice:violet-anvil@other.example/data",
            "https://api.example/fetch?url=https%3A%2F%2Falice%3Aviolet-anvil%40other.example%2Fdata",
            "https://api.example/fetch?url=https://alice%40other.example/data",
        ] {
            assert!(ProviderEndpointSpec::new(super::ProviderEndpointRequest {
                provider: "p".into(), endpoint: value.into(), params: alloc::collections::BTreeMap::new(),
            }).is_err(), "{value}");
            assert!(ProviderEndpointSpec::new(super::ProviderEndpointRequest {
                provider: "p".into(), endpoint: "e".into(),
                params: alloc::collections::BTreeMap::from([("tag".into(), value.into())]),
            }).is_err(), "{value}");
        }
        for value in [
            "https://api.example/fetch?url=https://other.example/data&email=alice@example.com",
            "https://api.example/fetch?url=https%3A%2F%2Fother.example%2Fdata",
            "https://api.example/fetch?url=cred://warehouse/source",
            "cred://warehouse/source",
        ] {
            assert!(
                ProviderEndpointSpec::new(super::ProviderEndpointRequest {
                    provider: "p".into(), endpoint: value.into(), params: alloc::collections::BTreeMap::new(),
                }).is_ok(),
                "{value}"
            );
        }
    }
}
