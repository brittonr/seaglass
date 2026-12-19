use super::*;
const POLICY_FINGERPRINT: &str = "policy:declarative-plan-only:v1";
const ARTIFACT_BYTES: &[u8] = b"fake plugin artifact";
const ENTRYPOINT: &str = "plan";
const PAYLOAD: &[u8] = b"{}";
const TIMEOUT_MS: u32 = 1_000;
const FUEL_UNITS: u64 = 10_000;
const MEMORY_BYTES: u64 = 1_048_576;
const OUTPUT_BYTES: u64 = 65_536;

#[derive(Debug, Clone, PartialEq, Eq)]
struct FakeInstance;

#[derive(Debug, Default)]
struct FakeRuntime {
    instantiate_calls: usize,
    entrypoint_calls: usize,
    captured_budget_identity: Option<String>,
    captured_budgets: Option<PluginRuntimeBudgets>,
}

impl PluginRuntimeAdapter for FakeRuntime {
    type Instance = FakeInstance;

    fn instantiate(
        &mut self,
        _manifest: &PluginManifest,
        budgets: PluginRuntimeBudgets,
        budget_policy_identity: &str,
    ) -> Result<Self::Instance, PluginHostError> {
        self.instantiate_calls += 1;
        self.captured_budgets = Some(budgets);
        self.captured_budget_identity = Some(budget_policy_identity.to_string());
        Ok(FakeInstance)
    }

    fn call_entrypoint(
        &mut self,
        _instance: &mut Self::Instance,
        function: &str,
        payload: &[u8],
    ) -> Result<Vec<u8>, PluginHostError> {
        assert_eq!(function, ENTRYPOINT);
        assert_eq!(payload, PAYLOAD);
        self.entrypoint_calls += 1;
        Ok(b"accepted".to_vec())
    }
}

#[test]
fn host_shell_invokes_runtime_after_admission_and_budget_capture() {
    let hash = seaglass_registry_model::artifact_blake3_hex(ARTIFACT_BYTES);
    let record = record(hash.clone());
    let manifest = manifest(vec![
        seaglass_registry_model::ProviderCapability::PureTransformPlan,
    ]);
    let admission = admission(&record, &manifest, &hash, budgets());
    let mut runtime = FakeRuntime::default();

    let output = invoke_plugin_entrypoint(admission, &mut runtime, ENTRYPOINT, PAYLOAD)
        .expect("admitted runtime call should succeed");

    assert_eq!(output, b"accepted".to_vec());
    assert_eq!(runtime.instantiate_calls, 1);
    assert_eq!(runtime.entrypoint_calls, 1);
    assert_eq!(runtime.captured_budgets, Some(budgets()));
    assert!(
        runtime
            .captured_budget_identity
            .as_deref()
            .is_some_and(|identity| identity.starts_with("plugin-runtime-budget-policy:blake3:"))
    );
}

#[test]
fn host_shell_rejects_hash_drift_before_runtime_construction() {
    let hash = seaglass_registry_model::artifact_blake3_hex(ARTIFACT_BYTES);
    let wrong_hash = seaglass_registry_model::artifact_blake3_hex(b"different artifact");
    let record = record(hash);
    let manifest = manifest(vec![
        seaglass_registry_model::ProviderCapability::PureTransformPlan,
    ]);
    let admission = admission(&record, &manifest, &wrong_hash, budgets());
    let mut runtime = FakeRuntime::default();

    let result = construct_plugin_runtime(admission, &mut runtime);

    assert!(matches!(result, Err(PluginHostError::Admission(_))));
    assert_eq!(runtime.instantiate_calls, 0);
    assert_eq!(runtime.entrypoint_calls, 0);
}

#[test]
fn host_shell_rejects_quarantined_plugins_before_runtime_construction() {
    let hash = seaglass_registry_model::artifact_blake3_hex(ARTIFACT_BYTES);
    let mut record = record(hash.clone());
    record.lifecycle_state = seaglass_registry_model::PluginLifecycleState::Quarantined;
    let manifest = manifest(vec![
        seaglass_registry_model::ProviderCapability::PureTransformPlan,
    ]);
    let admission = admission(&record, &manifest, &hash, budgets());
    let mut runtime = FakeRuntime::default();

    let result = construct_plugin_runtime(admission, &mut runtime);

    assert!(
        matches!(result, Err(PluginHostError::Admission(message)) if message.contains("plugin_lifecycle_quarantined"))
    );
    assert_eq!(runtime.instantiate_calls, 0);
    assert_eq!(runtime.entrypoint_calls, 0);
}

#[test]
fn host_shell_rejects_missing_budget_before_runtime_construction() {
    let hash = seaglass_registry_model::artifact_blake3_hex(ARTIFACT_BYTES);
    let record = record(hash.clone());
    let manifest = manifest(vec![
        seaglass_registry_model::ProviderCapability::PureTransformPlan,
    ]);
    let missing_budget = PluginRuntimeBudgets {
        timeout_ms: Some(TIMEOUT_MS),
        fuel_units: None,
        memory_bytes: Some(MEMORY_BYTES),
        output_bytes: Some(OUTPUT_BYTES),
    };
    let admission = admission(&record, &manifest, &hash, missing_budget);
    let mut runtime = FakeRuntime::default();

    let result = construct_plugin_runtime(admission, &mut runtime);

    assert!(matches!(result, Err(PluginHostError::Admission(_))));
    assert_eq!(runtime.instantiate_calls, 0);
}

#[test]
fn host_shell_rejects_ambient_host_functions_before_runtime_construction() {
    let hash = seaglass_registry_model::artifact_blake3_hex(ARTIFACT_BYTES);
    let record = record(hash.clone());
    let manifest = manifest(vec![
        seaglass_registry_model::ProviderCapability::PureTransformPlan,
    ]);
    let mut admission = admission(&record, &manifest, &hash, budgets());
    admission.host_functions = HostFunctionPolicy {
        network: true,
        ..HostFunctionPolicy::none()
    };
    let mut runtime = FakeRuntime::default();

    let result = construct_plugin_runtime(admission, &mut runtime);

    assert!(matches!(result, Err(PluginHostError::Admission(_))));
    assert_eq!(runtime.instantiate_calls, 0);
}

fn budgets() -> PluginRuntimeBudgets {
    PluginRuntimeBudgets {
        timeout_ms: Some(TIMEOUT_MS),
        fuel_units: Some(FUEL_UNITS),
        memory_bytes: Some(MEMORY_BYTES),
        output_bytes: Some(OUTPUT_BYTES),
    }
}

fn admission<'a>(
    record: &'a seaglass_registry_model::PluginInstallRecord,
    manifest: &'a PluginManifest,
    hash: &'a str,
    runtime_budgets: PluginRuntimeBudgets,
) -> PluginHostAdmission<'a> {
    PluginHostAdmission {
        install: PluginInstallAdmission {
            record,
            manifest,
            artifact: seaglass_registry_model::PluginArtifactFacts { blake3_hash: hash },
            expected_policy_fingerprint: POLICY_FINGERPRINT,
        },
        runtime_budgets,
        host_functions: HostFunctionPolicy::none(),
    }
}

fn record(hash: String) -> seaglass_registry_model::PluginInstallRecord {
    seaglass_registry_model::PluginInstallRecord {
        provider_name: "host-fixture".to_string(),
        provider_version: "0.1.0".to_string(),
        abi_version: seaglass_registry_model::PLUGIN_ABI_VERSION.to_string(),
        artifact: seaglass_registry_model::PluginArtifactLock {
            reference: "host://plugins/host-fixture.wasm".to_string(),
            blake3_hash: hash,
        },
        manifest_blake3_hash: seaglass_registry_model::manifest_blake3_hex(&manifest(vec![
            seaglass_registry_model::ProviderCapability::PureTransformPlan,
        ]))
        .expect("manifest hashes"),
        allowed_capabilities: vec![seaglass_registry_model::ProviderCapability::PureTransformPlan],
        policy_fingerprint: POLICY_FINGERPRINT.to_string(),
        runtime_budget_identity: "plugin-runtime-budget-policy:blake3:host-fixture".to_string(),
        product_kind: seaglass_registry_model::ProductKind::DeclarativeTransformPlanProvider,
        adapter: seaglass_registry_model::ProviderAdapterKind::ExtismWasm,
        signature: seaglass_registry_model::PluginSignatureLock {
            identity: "sigstore:host-fixture-signature".to_string(),
            signing_key_identity: "sigstore:host-fixture-key".to_string(),
            state: seaglass_registry_model::PluginSignatureState::Verified,
        },
        support_status: seaglass_registry_model::ProductSupportStatus::Staged,
        revocation_state: seaglass_registry_model::PluginRevocationState::Active,
        lifecycle_state: seaglass_registry_model::PluginLifecycleState::Active,
        provenance: None,
        owner: "plugin-system".to_string(),
        review_notes: "fake runtime fixture".to_string(),
    }
}

fn manifest(capabilities: Vec<seaglass_registry_model::ProviderCapability>) -> PluginManifest {
    PluginManifest {
        abi_version: seaglass_registry_model::PLUGIN_ABI_VERSION.to_string(),
        provider: seaglass_registry_model::ProviderMetadata {
            name: "host-fixture".to_string(),
            version: "0.1.0".to_string(),
            display_name: "Host fixture".to_string(),
            description: "fixture".to_string(),
            adapter: seaglass_registry_model::ProviderAdapterKind::ExtismWasm,
            capabilities,
        },
        operations: Vec::new(),
        source_endpoints: Vec::new(),
        sink_endpoints: Vec::new(),
        transform_endpoints: Vec::new(),
    }
}
