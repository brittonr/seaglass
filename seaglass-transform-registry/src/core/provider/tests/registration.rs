#[test]
fn provider_registry_owner_path_merges_manifests_deterministically() {
    let mut registry = super::AbiProviderRegistry::new();
    let first = static_manifest_with_operation(OperationManifestRequest {
        provider: "z-provider",
        operation: "zeta",
    });
    let second = static_manifest_with_operation(OperationManifestRequest {
        provider: "a-provider",
        operation: "alpha",
    });

    let first_result = registry.register_manifest(first);
    let second_result = registry.register_manifest(second);
    let provider_names: Vec<String> = registry
        .list_manifests()
        .into_iter()
        .map(|manifest| manifest.provider.name)
        .collect();
    let operation_names: Vec<String> = registry
        .list_operations()
        .into_iter()
        .map(|operation| operation.name)
        .collect();
    let operation_ids: Vec<String> = registry
        .list_operation_ids()
        .into_iter()
        .map(|id| id.canonical_name())
        .collect();

    assert!(first_result.is_ok());
    assert!(second_result.is_ok());
    assert_eq!(provider_names, vec!["a-provider", "z-provider"]);
    assert_eq!(operation_names, vec!["alpha", "zeta"]);
    assert_eq!(
        operation_ids,
        vec![
            "a-provider/alpha".to_string(),
            "z-provider/zeta".to_string()
        ]
    );
}

#[test]
fn provider_registry_owner_path_resolves_endpoints_deterministically() {
    let mut registry = super::AbiProviderRegistry::new();
    let zed = static_manifest_with_endpoints(
        "z-provider",
        vec![endpoint_metadata(
            "read_parquet",
            crate::EndpointMode::Source,
        )],
        vec![endpoint_metadata(
            "write_parquet",
            crate::EndpointMode::Sink,
        )],
    );
    let alpha = static_manifest_with_endpoints(
        "a-provider",
        vec![endpoint_metadata("read_arrow", crate::EndpointMode::Source)],
        vec![endpoint_metadata("write_arrow", crate::EndpointMode::Sink)],
    );

    let zed_result = registry.register_manifest(zed);
    let alpha_result = registry.register_manifest(alpha);
    let source_names: Vec<String> = registry
        .list_source_endpoints()
        .into_iter()
        .map(|(provider, endpoint)| format!("{provider}/{}", endpoint.name))
        .collect();
    let sink_names: Vec<String> = registry
        .list_sink_endpoints()
        .into_iter()
        .map(|(provider, endpoint)| format!("{provider}/{}", endpoint.name))
        .collect();
    let resolved_source = registry.resolve_source_endpoint("z-provider", "read_parquet");
    let resolved_sink = registry.resolve_sink_endpoint("a-provider", "write_arrow");
    let mode_mismatch = registry.resolve_sink_endpoint("z-provider", "read_parquet");

    assert!(zed_result.is_ok());
    assert!(alpha_result.is_ok());
    assert_eq!(
        source_names,
        vec![
            "a-provider/read_arrow".to_string(),
            "z-provider/read_parquet".to_string()
        ]
    );
    assert_eq!(
        sink_names,
        vec![
            "a-provider/write_arrow".to_string(),
            "z-provider/write_parquet".to_string()
        ]
    );
    assert!(matches!(
        resolved_source,
        Some((ref manifest, ref endpoint))
            if manifest.provider.name == "z-provider"
                && endpoint.name == "read_parquet"
                && endpoint.mode == crate::EndpointMode::Source
    ));
    assert!(matches!(
        resolved_sink,
        Some((ref manifest, ref endpoint))
            if manifest.provider.name == "a-provider"
                && endpoint.name == "write_arrow"
                && endpoint.mode == crate::EndpointMode::Sink
    ));
    assert!(mode_mismatch.is_none());
}
