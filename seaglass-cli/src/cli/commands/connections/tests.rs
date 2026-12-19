use super::{build_catalog, format_text_catalog, Options, CONNECTIONS_CATALOG_SCHEMA_VERSION};

#[test]
fn builtin_catalog_lists_all_seven_connectors_with_capabilities() {
    let report = build_catalog(&Options {
        provider_port_paths: Vec::new(),
        discover_roots: Vec::new(),
        is_json: false,
    })
    .expect("catalog should build");
    assert_eq!(report.schema_version, CONNECTIONS_CATALOG_SCHEMA_VERSION);
    assert_eq!(report.builtin_count, 7);
    let names: Vec<&str> = report.connectors.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "local-file",
            "duckdb",
            "sqlite",
            "postgres",
            "mysql",
            "s3",
            "http-webhook",
        ]
    );
    let text = format_text_catalog(&report);
    assert!(text.contains("duckdb://"));
    assert!(text.contains("http-webhook"));
    assert!(text.contains("s3://"));
}

#[test]
fn discover_roots_surface_attested_process_port_descriptors() {
    let root = tempfile::tempdir().expect("discover root");
    let bin = root.path().join("demo-port");
    std::fs::write(&bin, b"demo-binary").expect("write bin");
    let digest = seaglass_runtime::process_ports::process_port_blake3_hex(b"demo-binary");
    let descriptor = serde_json::json!({
        "schema_version": seaglass_runtime::process_ports::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
        "executable": bin.to_string_lossy(),
        "executable_blake3": digest,
        "args": [],
        "timeout_ms": 5000,
        "max_response_bytes": 1048576,
        "max_rows": 1000,
        "max_payload_bytes": 1048576,
        "allowed_capabilities": ["source_read", "process_spawn"]
    });
    std::fs::write(
        root.path().join("demo.process-port.json"),
        serde_json::to_vec_pretty(&descriptor).expect("encode descriptor"),
    )
    .expect("write descriptor");

    let report = build_catalog(&Options {
        provider_port_paths: Vec::new(),
        discover_roots: vec![root.path().to_path_buf()],
        is_json: true,
    })
    .expect("catalog with discover");
    assert_eq!(report.discovered_count, 1);
    assert_eq!(report.discovered[0].attestation_status, "pinned_match");
    let json = serde_json::to_string(&report).expect("serialize json");
    assert!(json.contains("seaglass.connections-catalog.v1"));
}
