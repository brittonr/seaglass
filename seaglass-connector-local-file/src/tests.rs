use crate::*;
use seaglass_transform_registry::*;

const TEST_MAX_NAME_BYTES: u32 = 64;
const TEST_MAX_PARAMETERS: u32 = 8;
const TEST_MAX_PLAN_DEPTH: u32 = 4;
const TEST_MAX_PLAN_STEPS: u32 = 8;
const TEST_MAX_PAYLOAD_BYTES: u64 = 16;
const TEST_MAX_ROWS: u64 = 4;
const TEST_MAX_ENDPOINT_BYTES: u32 = 64;
const TEST_ROOT: &str = "fixture-root";
const UNKNOWN_ENDPOINT: &str = "unknown_endpoint";

fn test_limits() -> AbiLimits {
    AbiLimits {
        max_name_bytes: TEST_MAX_NAME_BYTES,
        max_parameters: TEST_MAX_PARAMETERS,
        max_plan_depth: TEST_MAX_PLAN_DEPTH,
        max_plan_steps: TEST_MAX_PLAN_STEPS,
        max_payload_bytes: TEST_MAX_PAYLOAD_BYTES,
        max_rows: TEST_MAX_ROWS,
        max_endpoint_bytes: TEST_MAX_ENDPOINT_BYTES,
    }
}

fn local_file_capabilities() -> Vec<ProviderCapability> {
    vec![
        ProviderCapability::SourceRead,
        ProviderCapability::SinkWrite,
        ProviderCapability::FilesystemRead,
        ProviderCapability::FilesystemWrite,
    ]
}

fn provider() -> LocalFileIoProvider {
    LocalFileIoProvider::new(TEST_ROOT, test_limits(), local_file_capabilities())
}

#[test]
fn owner_path_policy_accepts_relative_artifact_path() {
    let decision = validate_local_file_relative_path("fixture/data.arrow")
        .expect("relative artifact path should validate");

    assert_eq!(
        decision.relative_path,
        std::path::PathBuf::from("fixture/data.arrow")
    );
}

#[test]
fn owner_path_policy_rejects_traversal_before_filesystem() {
    let error = validate_local_file_relative_path("../secret.arrow")
        .expect_err("traversal should fail before filesystem access");

    assert!(matches!(
        error,
        TransformRegistryError::LocalEndpointDenied { function, .. }
            if function == "local file path"
    ));
}

#[test]
fn owner_manifest_exposes_local_file_endpoints() {
    let manifest = provider().manifest();

    assert_eq!(manifest.provider.name, LOCAL_FILE_PROVIDER_NAME);
    assert_eq!(manifest.source_endpoints.len(), 1);
    assert_eq!(manifest.sink_endpoints.len(), 1);
    assert_eq!(
        manifest.source_endpoints[0].name,
        LOCAL_FILE_SOURCE_ENDPOINT
    );
    assert_eq!(manifest.sink_endpoints[0].name, LOCAL_FILE_SINK_ENDPOINT);
    assert!(manifest.source_endpoints[0].sink_declaration.is_none());
    assert!(manifest.sink_endpoints[0].sink_declaration.is_some());
}

#[test]
fn owner_source_rejects_unknown_endpoint_before_filesystem_read() {
    let request = SourceRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: UNKNOWN_ENDPOINT.to_string(),
        params: std::collections::BTreeMap::new(),
        limits: test_limits(),
        allowed_capabilities: local_file_capabilities(),
    };

    let error = provider()
        .source(&request)
        .expect_err("unknown endpoint should fail before path resolution");

    assert!(matches!(
        error,
        TransformRegistryError::LocalEndpointFailed { function, .. }
            if function == "source"
    ));
}

#[test]
fn connector_root_exports_owner_provider_type() {
    let owner: crate::LocalFileIoProvider = provider();

    assert_eq!(owner.manifest().provider.name, LOCAL_FILE_PROVIDER_NAME);
}

#[cfg(unix)]
mod attestation;
#[cfg(unix)]
mod confinement;
#[cfg(unix)]
mod publication;
#[cfg(unix)]
mod support;
