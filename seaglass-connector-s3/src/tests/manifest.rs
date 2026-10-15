#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_manifest_declares_authority() {
    let provider = s3_provider();
    let manifest = provider.manifest();
    assert_eq!(manifest.provider.name, S3_OBJECT_STORE_PROVIDER_NAME);
    assert!(
        manifest
            .provider
            .capabilities
            .contains(&ProviderCapability::Network)
    );
    assert!(
        manifest
            .provider
            .capabilities
            .contains(&ProviderCapability::CredentialRef)
    );
    assert_eq!(
        manifest.source_endpoints[0].name,
        S3_OBJECT_STORE_SOURCE_ENDPOINT
    );
    assert_eq!(
        manifest.sink_endpoints[0].name,
        S3_OBJECT_STORE_SINK_ENDPOINT
    );
    assert!(manifest.source_endpoints[0].sink_declaration.is_none());
    assert!(manifest.sink_endpoints[0].sink_declaration.is_some());
}
