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

#[cfg(feature = "object-store-s3-adapter")]
fn backend_provider(backend: ObjectStoreBackend) -> S3ObjectStoreIoProvider<FakeS3Client> {
    S3ObjectStoreIoProvider::new(
        FakeS3Client::default(),
        s3_policy().with_backend(backend),
        s3_inventory_abi_limits(),
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
    )
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn gcs_and_azure_blob_backends_share_the_provider_core_with_their_own_identity() {
    for backend in [ObjectStoreBackend::Gcs, ObjectStoreBackend::AzureBlob] {
        let provider = backend_provider(backend);
        let manifest = provider.manifest();
        assert_eq!(manifest.provider.name, backend.provider_name());
        assert_eq!(manifest.provider.display_name, backend.display_name());
        assert_eq!(
            manifest.source_endpoints[0].capabilities,
            vec![
                ProviderCapability::SourceRead,
                ProviderCapability::Network,
                ProviderCapability::CredentialRef,
            ],
            "{backend:?} uses the shared source authority"
        );
        assert!(manifest.sink_endpoints[0].sink_declaration.is_some());
    }
    assert_eq!(ObjectStoreBackend::Gcs.provider_name(), "gcs-object-store");
    assert_eq!(
        ObjectStoreBackend::AzureBlob.provider_name(),
        "azure-blob-object-store"
    );
    assert_eq!(ObjectStoreBackend::Gcs.authority_label(), "bucket");
    assert_eq!(ObjectStoreBackend::AzureBlob.authority_label(), "container");
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn a_backend_refuses_a_request_naming_another_backends_provider() {
    let provider = backend_provider(ObjectStoreBackend::Gcs);
    let mut request = SourceRequest {
        provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
        endpoint: S3_OBJECT_STORE_SOURCE_ENDPOINT.to_string(),
        params: s3_params("datasets/a.parquet", TestObjectFormat("parquet")),
        limits: abi_limits(),
        allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
    };
    assert!(provider.source(&request).is_err());

    let provider = backend_provider(ObjectStoreBackend::AzureBlob);
    request.provider = "gcs-object-store".to_string();
    assert!(provider.source(&request).is_err());
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn each_backend_uses_its_own_artifact_scheme_and_receipt_identity() {
    for (backend, scheme) in [
        (ObjectStoreBackend::S3, "s3://"),
        (ObjectStoreBackend::Gcs, "gs://"),
        (ObjectStoreBackend::AzureBlob, "az://"),
    ] {
        let provider = backend_provider(backend);
        provider
            .client
            .insert("datasets/input.parquet", b"parquet-bytes".to_vec());
        let response = provider
            .source(&SourceRequest {
                provider: backend.provider_name().to_string(),
                endpoint: S3_OBJECT_STORE_SOURCE_ENDPOINT.to_string(),
                params: s3_params("datasets/input.parquet", TestObjectFormat("parquet")),
                limits: abi_limits(),
                allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
            })
            .unwrap_or_else(|error| panic!("{backend:?} read failed: {error}"));

        let artifact = response
            .output
            .artifact_ref
            .clone()
            .expect("source payload names its artifact");
        assert!(
            artifact.starts_with(scheme),
            "{backend:?} artifact ref {artifact} should use {scheme}"
        );
        let receipt = serde_json::to_string(&response.receipt).expect("receipt serializes");
        assert!(
            receipt.contains(backend.provider_name()),
            "{backend:?} receipt should name its backend: {receipt}"
        );
        assert!(!receipt.contains("parquet-bytes"));
    }
}
