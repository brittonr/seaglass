// Wire DTOs, base64 codec, and request/response framing live canonically in
// `seaglass-process-port-wire` and are re-exported through `crate::abi`.
// Host-config credential validation stays here where `seaglass-kernel` is available.

/// Decode and validate a host-supplied process-port configuration JSON document.
pub fn decode_process_port_host_config_json(
    bytes: &[u8],
) -> Result<ProcessPortHostConfig, AbiError> {
    let config: ProcessPortHostConfig = serde_json::from_slice(bytes).map_err(|_| AbiError {
        code: AbiErrorCode::InvalidManifest,
        message: "malformed process-port host config JSON".to_string(),
        provider: None,
        operation: None,
    })?;
    validate_process_port_host_config(&config)?;
    Ok(config)
}

/// Validate host-supplied process-port configuration before spawning any child process.
pub fn validate_process_port_host_config(config: &ProcessPortHostConfig) -> Result<(), AbiError> {
    if config.schema_version != PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION {
        return Err(AbiError {
            code: AbiErrorCode::InvalidManifest,
            message: "unsupported process-port host config schema_version".to_string(),
            provider: None,
            operation: None,
        });
    }
    let executable = config.executable.trim();
    if executable.is_empty() {
        return Err(AbiError {
            code: AbiErrorCode::InvalidParameters,
            message: "process-port executable must be non-empty".to_string(),
            provider: None,
            operation: None,
        });
    }
    if executable.contains('\0') || config.args.iter().any(|arg| arg.contains('\0')) {
        return Err(AbiError {
            code: AbiErrorCode::InvalidParameters,
            message: "process-port command contains NUL byte".to_string(),
            provider: None,
            operation: None,
        });
    }
    if seaglass_kernel::pipeline::free_text_contains_inline_credentials(executable)
        || config
            .args
            .iter()
            .any(|arg| seaglass_kernel::pipeline::free_text_contains_inline_credentials(arg))
    {
        return Err(AbiError {
            code: AbiErrorCode::CapabilityDenied,
            message: "process-port host command must not embed inline credentials".to_string(),
            provider: None,
            operation: None,
        });
    }
    if config.timeout_ms == 0 || config.max_response_bytes == 0 {
        return Err(AbiError {
            code: AbiErrorCode::LimitExceeded,
            message: "process-port timeout and byte/row limits must be non-zero".to_string(),
            provider: None,
            operation: None,
        });
    }
    if config.max_rows == 0 || config.max_payload_bytes == 0 {
        return Err(AbiError {
            code: AbiErrorCode::LimitExceeded,
            message: "process-port timeout and byte/row limits must be non-zero".to_string(),
            provider: None,
            operation: None,
        });
    }
    if !config
        .allowed_capabilities
        .contains(&ProviderCapability::ProcessSpawn)
    {
        return Err(AbiError {
            code: AbiErrorCode::CapabilityDenied,
            message: "process-port host config must explicitly allow process_spawn".to_string(),
            provider: None,
            operation: None,
        });
    }
    if let Some(handoff_dir) = config.handoff_dir.as_deref() {
        validate_process_port_handoff_dir(handoff_dir)?;
    }
    if let Some(digest) = config.executable_blake3.as_deref() {
        validate_executable_blake3(digest)?;
    }
    Ok(())
}

/// Validate a host-authorized `handoff_dir` configuration path.
pub fn validate_process_port_handoff_dir(handoff_dir: &str) -> Result<(), AbiError> {
    if handoff_dir.is_empty() || handoff_dir.trim() != handoff_dir {
        return Err(AbiError {
            code: AbiErrorCode::InvalidParameters,
            message: "process-port handoff_dir must be non-empty without surrounding whitespace"
                .to_string(),
            provider: None,
            operation: None,
        });
    }
    if handoff_dir.chars().any(char::is_control) {
        return Err(AbiError {
            code: AbiErrorCode::InvalidParameters,
            message: "process-port handoff_dir must not contain control characters".to_string(),
            provider: None,
            operation: None,
        });
    }
    if !handoff_dir.starts_with('/') {
        return Err(AbiError {
            code: AbiErrorCode::InvalidParameters,
            message: "process-port handoff_dir must be an absolute filesystem path".to_string(),
            provider: None,
            operation: None,
        });
    }
    if handoff_dir
        .split(['/', '\\'])
        .any(|segment| segment == "..")
    {
        return Err(AbiError {
            code: AbiErrorCode::InvalidParameters,
            message: "process-port handoff_dir must not contain '..' path traversal".to_string(),
            provider: None,
            operation: None,
        });
    }
    if seaglass_kernel::pipeline::free_text_contains_inline_credentials(handoff_dir) {
        return Err(AbiError {
            code: AbiErrorCode::CapabilityDenied,
            message: "process-port handoff_dir must not embed inline credentials".to_string(),
            provider: None,
            operation: None,
        });
    }
    Ok(())
}

#[cfg(test)]
mod process_port_tests {
    use super::*;

    #[test]
    fn base64_roundtrip_and_canonical_rejection() {
        for sample in [&b""[..], b"a", b"ab", b"abc", b"PAR1\x00\xff\x10\x7f"] {
            let encoded = encode_standard_base64(sample);
            let decoded = decode_standard_base64(&encoded).expect("canonical base64 decodes");
            assert_eq!(decoded, sample);
        }
        assert!(decode_standard_base64("abc").is_err());
        assert!(decode_standard_base64("AB==").is_err());
        assert!(decode_standard_base64("A=AA").is_err());
        assert!(decode_standard_base64("AA A").is_err());
    }

    #[test]
    fn host_config_rejects_missing_spawn_cap_and_inline_credentials() {
        let mut config = ProcessPortHostConfig {
            schema_version: PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION.to_string(),
            executable: "/usr/bin/env".to_string(),
            args: vec![
                "--snapshot".to_string(),
                "/secure/snapshot.json".to_string(),
            ],
            timeout_ms: 5_000,
            max_response_bytes: 1_048_576,
            max_rows: 100_000,
            max_payload_bytes: 16 * 1024 * 1024,
            allowed_capabilities: vec![
                ProviderCapability::SinkWrite,
                ProviderCapability::ProcessSpawn,
            ],
            handoff_dir: None,
            inline_payload_threshold_bytes: None,
            session_mode: None,
            sandbox: None,
            preferred_format: None,
            handoff_transport: None,
            executable_blake3: None,
        };
        assert!(validate_process_port_host_config(&config).is_ok());
        assert_eq!(
            config.effective_inline_payload_threshold_bytes(),
            DEFAULT_PROCESS_PORT_INLINE_PAYLOAD_THRESHOLD_BYTES
        );
        assert_eq!(
            config.effective_session_mode(),
            ProcessPortSessionMode::SingleShot
        );
        assert_eq!(config.effective_sandbox(), ProcessPortSandboxPolicy::None);
        assert_eq!(
            config.effective_preferred_format(),
            DataPlaneFormat::Parquet
        );
        assert_eq!(
            config.effective_handoff_transport(),
            ProcessPortHandoffTransport::File0600
        );

        config.allowed_capabilities = vec![ProviderCapability::SinkWrite];
        assert!(validate_process_port_host_config(&config).is_err());

        config.allowed_capabilities = vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::ProcessSpawn,
        ];
        config
            .args
            .push("https://alice:secret@tenant.example/api".to_string());
        assert!(validate_process_port_host_config(&config).is_err());
    }

    #[test]
    fn host_config_validates_handoff_dir_sandbox_preferred_format_and_v1_compat() {
        let legacy_json = br#"{
            "schema_version": "seaglass.process-port-host.v1",
            "executable": "/usr/bin/env",
            "args": [],
            "timeout_ms": 5000,
            "max_response_bytes": 1048576,
            "max_rows": 1000,
            "max_payload_bytes": 4194304,
            "allowed_capabilities": ["sink_write", "process_spawn"]
        }"#;
        let legacy = decode_process_port_host_config_json(legacy_json)
            .expect("legacy config without new optional fields decodes");
        assert_eq!(legacy.handoff_dir, None);
        assert_eq!(legacy.inline_payload_threshold_bytes, None);
        assert_eq!(legacy.sandbox, None);
        assert_eq!(legacy.preferred_format, None);
        assert_eq!(legacy.handoff_transport, None);
        assert_eq!(legacy.executable_blake3, None);
        let serialized_legacy = serde_json::to_string(&legacy).expect("serialize legacy config");
        assert!(!serialized_legacy.contains("sandbox"));
        assert!(!serialized_legacy.contains("preferred_format"));
        assert!(!serialized_legacy.contains("handoff_transport"));
        assert!(!serialized_legacy.contains("executable_blake3"));

        let extended_json = br#"{
            "schema_version": "seaglass.process-port-host.v1",
            "executable": "/usr/bin/env",
            "args": [],
            "timeout_ms": 5000,
            "max_response_bytes": 1048576,
            "max_rows": 1000,
            "max_payload_bytes": 4194304,
            "allowed_capabilities": ["transform_execute", "process_spawn", "chunked_streaming"],
            "sandbox": "read_only_handoff",
            "preferred_format": "arrow_ipc",
            "handoff_transport": "memfd_sealed",
            "executable_blake3": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        }"#;
        let extended = decode_process_port_host_config_json(extended_json).expect(
            "extended config with sandbox, preferred_format, handoff_transport, and executable_blake3 decodes",
        );
        assert_eq!(
            extended.executable_blake3.as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert_eq!(
            extended.sandbox,
            Some(ProcessPortSandboxPolicy::ReadOnlyHandoff)
        );
        assert_eq!(
            extended.effective_sandbox(),
            ProcessPortSandboxPolicy::ReadOnlyHandoff
        );
        assert_eq!(extended.preferred_format, Some(DataPlaneFormat::ArrowIpc));
        assert_eq!(
            extended.effective_preferred_format(),
            DataPlaneFormat::ArrowIpc
        );
        assert_eq!(
            extended.handoff_transport,
            Some(ProcessPortHandoffTransport::MemfdSealed)
        );
        assert_eq!(
            extended.effective_handoff_transport(),
            ProcessPortHandoffTransport::MemfdSealed
        );

        let mut bad_pin = extended.clone();
        bad_pin.executable_blake3 = Some("NOT-A-VALID-HEX-DIGEST".to_string());
        assert!(validate_process_port_host_config(&bad_pin).is_err());

        let mut upper_pin = extended;
        upper_pin.executable_blake3 = Some("A".repeat(64));
        assert!(validate_process_port_host_config(&upper_pin).is_err());

        let mut config = legacy;
        config.handoff_dir = Some("/var/run/seaglass/handoff".to_string());
        config.inline_payload_threshold_bytes = Some(0);
        assert!(validate_process_port_host_config(&config).is_ok());
        assert_eq!(config.effective_inline_payload_threshold_bytes(), 0);

        for bad_dir in [
            "",
            "   ",
            "relative/dir",
            "file:///tmp/handoff",
            "/tmp/../etc",
            "/tmp/handoff\0bad",
            "/tmp/handoff\nbad",
            "/tmp/password=secret",
        ] {
            config.handoff_dir = Some(bad_dir.to_string());
            assert!(
                validate_process_port_host_config(&config).is_err(),
                "expected handoff_dir {bad_dir:?} to be rejected"
            );
        }
    }

    #[test]
    fn payload_xor_and_artifact_ref_validation() {
        let digest = blake3::hash(b"PAR1-test").to_hex().to_string();
        let base = ProcessPortPayload {
            format: DataPlaneFormat::Parquet,
            bytes_base64: Some(encode_standard_base64(b"PAR1-test")),
            artifact_ref: None,
            row_count: Some(1),
            byte_count: 9,
            schema_hash: digest.clone(),
            data_hash: digest.clone(),
            batch_index: None,
            is_final: None,
            handoff_transport: None,
        };
        assert!(validate_process_port_payload(&base).is_ok());

        let mut both_some = base.clone();
        both_some.artifact_ref = Some("/tmp/handoff/file.parquet".to_string());
        assert!(validate_process_port_payload(&both_some).is_err());

        let mut both_none = base.clone();
        both_none.bytes_base64 = None;
        assert!(validate_process_port_payload(&both_none).is_err());

        let mut valid_ref = both_none.clone();
        valid_ref.artifact_ref = Some("/tmp/handoff/file.parquet".to_string());
        assert!(validate_process_port_payload(&valid_ref).is_ok());

        let mut bad_hash = valid_ref.clone();
        bad_hash.data_hash = "ABCDEF".repeat(10) + "ABCD";
        assert!(validate_process_port_payload(&bad_hash).is_err());

        for bad_ref in [
            "",
            "relative/file.parquet",
            "file:///tmp/handoff/file.parquet",
            "/tmp/handoff/",
            "/tmp/handoff/../escape.parquet",
            "/tmp/handoff/file\0.parquet",
            "/tmp/handoff/file\n.parquet",
        ] {
            let mut invalid = both_none.clone();
            invalid.artifact_ref = Some(bad_ref.to_string());
            assert!(
                validate_process_port_payload(&invalid).is_err(),
                "expected artifact_ref {bad_ref:?} to be rejected"
            );
        }
    }

    #[test]
    fn payload_wire_roundtrip_verifies_digest() {
        let bytes = b"PAR1-test-payload".to_vec();
        let data_hash = blake3::hash(&bytes).to_hex().to_string();
        let payload = DataPlanePayload {
            format: DataPlaneFormat::Parquet,
            bytes: Some(bytes.clone()),
            artifact_ref: None,
            row_count: Some(2),
            byte_count: bytes.len() as u64,
            schema_hash: blake3::hash(b"schema").to_hex().to_string(),
            data_hash,
        };
        let wire = ProcessPortPayload::from_data_plane(&payload).expect("encode payload");
        let limits = AbiLimits {
            max_name_bytes: 128,
            max_parameters: 16,
            max_plan_depth: 32,
            max_plan_steps: 256,
            max_payload_bytes: 1024,
            max_rows: 100,
            max_endpoint_bytes: 512,
        };
        let decoded = wire
            .clone()
            .into_data_plane(limits)
            .expect("decode payload");
        assert_eq!(decoded, payload);

        let mut tampered = wire;
        tampered.data_hash = "0".repeat(64);
        assert!(tampered.into_data_plane(limits).is_err());
    }
}
