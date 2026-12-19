fn host_config_json(extra_field: &str) -> String {
    let version = seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION;
    format!(
        r#"{{
            "schema_version": "{version}",
            "executable": "/usr/bin/env",
            "args": [],
            "timeout_ms": 5000,
            "max_response_bytes": 1048576,
            "max_rows": 1000,
            "max_payload_bytes": 4194304,
            "allowed_capabilities": ["sink_write", "process_spawn"]{extra_field}
        }}"#
    )
}

#[test]
fn process_port_host_config_session_mode_roundtrip_and_unknown_rejection(
) -> Result<(), Box<dyn std::error::Error>> {
    let omitted = seaglass_registry_model::decode_process_port_host_config_json(
        host_config_json("").as_bytes(),
    )
    .map_err(|error| error.message)?;
    assert_eq!(omitted.session_mode, None);
    assert_eq!(
        omitted.effective_session_mode(),
        seaglass_registry_model::ProcessPortSessionMode::SingleShot
    );
    let serialized_omitted = serde_json::to_string(&omitted)?;
    assert!(
        !serialized_omitted.contains("session_mode"),
        "omitted session_mode must stay omitted on serialization: {serialized_omitted}"
    );

    for (raw, expected) in [
        (
            "single_shot",
            seaglass_registry_model::ProcessPortSessionMode::SingleShot,
        ),
        (
            "persistent_ndjson",
            seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson,
        ),
    ] {
        let json = host_config_json(&format!(r#", "session_mode": "{raw}""#));
        let decoded =
            seaglass_registry_model::decode_process_port_host_config_json(json.as_bytes())
                .map_err(|error| error.message)?;
        assert_eq!(decoded.session_mode, Some(expected));
        assert_eq!(decoded.effective_session_mode(), expected);
        let serialized = serde_json::to_string(&decoded)?;
        assert!(serialized.contains(&format!(r#""session_mode":"{raw}""#)));
        let reparsed =
            seaglass_registry_model::decode_process_port_host_config_json(serialized.as_bytes())
                .map_err(|error| error.message)?;
        assert_eq!(reparsed, decoded);
    }

    for unknown in ["streaming", "persistent", "SINGLE_SHOT", "ndjson", ""] {
        let json = host_config_json(&format!(r#", "session_mode": "{unknown}""#));
        assert!(
            seaglass_registry_model::decode_process_port_host_config_json(json.as_bytes()).is_err(),
            "unknown session_mode {unknown:?} must fail closed"
        );
    }
    Ok(())
}
