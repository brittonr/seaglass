#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_reports_client_write_failure_without_success_receipt() {
    #[derive(Debug, Clone, Default)]
    struct UnavailableAdapter;
    impl S3ObjectStoreClient for UnavailableAdapter {
        fn get_object(&self, _target: S3ObjectTarget<'_>) -> RegistryResult<S3ObjectMaterial> {
            unreachable!("sink-only S3 failure test")
        }

        fn put_object(&self, _request: S3ObjectWrite<'_>) -> RegistryResult<S3ObjectMaterial> {
            Err(local_endpoint_failed("s3 sink", "object write failed"))
        }

        fn list_prefix_inventory(
            &self,
            _query: S3PrefixInventoryQuery<'_>,
        ) -> RegistryResult<S3PrefixInventoryMaterial> {
            unreachable!("sink-only S3 failure test")
        }
    }
    let provider = S3ObjectStoreIoProvider::new(
        UnavailableAdapter,
        s3_policy(),
        s3_inventory_abi_limits(),
        vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
    );
    let mut params = s3_params("datasets/failure.arrow", TestObjectFormat("arrow_ipc"));
    params.insert(
        S3_WRITE_MODE_PARAM.to_string(),
        AbiValue::String(S3_WRITE_MODE_OVERWRITE.to_string()),
    );
    params.insert(
        S3_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("s3-failure-idem".to_string()),
    );

    let result = provider.sink(&SinkRequest {
        provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
        endpoint: S3_OBJECT_STORE_SINK_ENDPOINT.to_string(),
        params,
        input: data_payload(b"payload".to_vec()),
        limits: abi_limits(),
        allowed_capabilities: s3_capabilities(ProviderCapability::SinkWrite),
    });

    let error = result.expect_err("object-store write failure must propagate");
    let TransformRegistryError::LocalEndpointFailed { function, reason } = error else {
        panic!("object-store write must report a local endpoint failure");
    };
    assert_eq!(function, "s3 sink");
    assert_eq!(reason, "object write failed");
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_rejects_oversized_sink_and_create_new_conflict() {
    let provider = s3_provider();
    let mut params = s3_params("datasets/output.arrow", TestObjectFormat("arrow_ipc"));
    params.insert(
        S3_WRITE_MODE_PARAM.to_string(),
        AbiValue::String(S3_WRITE_MODE_CREATE_NEW.to_string()),
    );
    params.insert(
        S3_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("s3-conflict-idem".to_string()),
    );
    let oversized = DataPlanePayload {
        byte_count: 17,
        bytes: Some(vec![0; 17]),
        ..data_payload(Vec::new())
    };
    assert!(
        provider
            .sink(&SinkRequest {
                provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
                endpoint: S3_OBJECT_STORE_SINK_ENDPOINT.to_string(),
                params: params.clone(),
                input: oversized,
                limits: abi_limits(),
                allowed_capabilities: s3_capabilities(ProviderCapability::SinkWrite),
            })
            .is_err()
    );

    assert!(
        provider
            .sink(&SinkRequest {
                provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
                endpoint: S3_OBJECT_STORE_SINK_ENDPOINT.to_string(),
                params: params.clone(),
                input: data_payload(b"first".to_vec()),
                limits: abi_limits(),
                allowed_capabilities: s3_capabilities(ProviderCapability::SinkWrite),
            })
            .is_ok()
    );
    assert!(
        provider
            .sink(&SinkRequest {
                provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
                endpoint: S3_OBJECT_STORE_SINK_ENDPOINT.to_string(),
                params,
                input: data_payload(b"second".to_vec()),
                limits: abi_limits(),
                allowed_capabilities: s3_capabilities(ProviderCapability::SinkWrite),
            })
            .is_err()
    );
}
