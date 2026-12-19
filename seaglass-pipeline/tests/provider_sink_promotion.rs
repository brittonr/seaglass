use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use chrono::TimeZone;
use polars::df;
use seaglass_kernel::pipeline::config::{ProviderEndpointRequest, ProviderEndpointSpec};
use seaglass_kernel::pipeline::{IoConfig, OutputEndpoint};
use seaglass_pipeline::executor::{
    execute_pipeline_with_failure_receipt, ExecutionFailureReceiptError, ExecutionOptions,
    ExecutorError,
};
use seaglass_pipeline::provider_execution::{plan_sink, write_sink_with_plan};
use seaglass_pipeline::Pipeline;
use seaglass_registry_model::{
    AbiLimits, AbiValue, CacheDecision, EndpointMetadata, EndpointMode, ExecutionMode,
    ExecutionReceipt, ExecutionReceiptStatus, ParameterField, ParameterSchema, ParameterValueType,
    PluginManifest, PluginSinkDeclaration, PluginSinkWriteMode, ProviderAdapterKind,
    ProviderCapability, ProviderDispatchError, ProviderEndpointDispatcher, ProviderEndpointHost,
    ProviderEndpointPolicy, ProviderEndpointRegistry, ProviderHostCapability, ProviderHostError,
    ProviderMetadata, SharedSinkBoundsFacts, SharedSinkFormat, SharedSinkPolicyFacts,
    SharedSinkTargetFacts, SharedSinkTargetKind, SharedSinkWriteMode, SinkRequest, SinkResponse,
    SourceRequest, SourceResponse, TableSchemaRef, PLUGIN_ABI_VERSION,
};

#[derive(Debug, Clone)]
struct FakeSinkScenario {
    target_kind: SharedSinkTargetKind,
    declaration: PluginSinkDeclaration,
    write_mode: SharedSinkWriteMode,
    allow_overwrite: bool,
    require_idempotency: bool,
    plan_idempotency_key: Option<String>,
    second_require_idempotency: Option<bool>,
    second_idempotency_key: Option<String>,
    transaction_ref: Option<String>,
    receipt_idempotency_key: Option<String>,
    receipt_transaction_ref: Option<String>,
    receipt_status: ExecutionReceiptStatus,
}

#[derive(Debug)]
struct FakePromotionHost {
    scenario: FakeSinkScenario,
    facts_calls: AtomicUsize,
}

impl FakePromotionHost {
    fn new(scenario: FakeSinkScenario) -> Self {
        Self {
            scenario,
            facts_calls: AtomicUsize::new(0),
        }
    }

    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: ProviderMetadata {
                name: "mock-promoter".to_string(),
                version: "1.0.0".to_string(),
                display_name: "Mock Promoter".to_string(),
                description: "Vendor-neutral promotion sink test double".to_string(),
                adapter: ProviderAdapterKind::Process,
                capabilities: vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::ProcessSpawn,
                ],
            },
            operations: Vec::new(),
            source_endpoints: Vec::new(),
            sink_endpoints: vec![EndpointMetadata {
                name: "promote".to_string(),
                mode: EndpointMode::Sink,
                display_name: "Promote".to_string(),
                description: "Promotion sink endpoint".to_string(),
                parameter_schema: ParameterSchema {
                    fields: vec![ParameterField {
                        name: "batch_id".to_string(),
                        value_type: ParameterValueType::String,
                        required: true,
                        description: "Batch identifier".to_string(),
                        default_value: None,
                    }],
                    allow_extra: false,
                },
                table_schema: TableSchemaRef::Any,
                capabilities: vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::ProcessSpawn,
                ],
                sink_declaration: Some(self.scenario.declaration.clone()),
            }],
            transform_endpoints: Vec::new(),
        }
    }
}

impl ProviderEndpointRegistry for FakePromotionHost {
    fn resolve_source_endpoint(
        &self,
        _provider: &str,
        _endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        None
    }

    fn resolve_sink_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        if provider != "mock-promoter" || endpoint != "promote" {
            return None;
        }
        let manifest = self.manifest();
        let meta = manifest.sink_endpoints[0].clone();
        Some((manifest, meta))
    }

    fn resolve_transform_endpoint(
        &self,
        _provider: &str,
        _endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        None
    }
}

impl ProviderEndpointDispatcher for FakePromotionHost {
    fn source(&self, _request: SourceRequest) -> Result<SourceResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("source unsupported"))
    }

    fn transform(
        &self,
        _request: seaglass_registry_model::TransformRequest,
    ) -> Result<seaglass_registry_model::TransformResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("transform unsupported"))
    }

    fn sink(&self, request: SinkRequest) -> Result<SinkResponse, ProviderDispatchError> {
        let mut hasher = blake3::Hasher::new();
        serde_json::to_writer(&mut hasher, &request.params).expect("hash params");
        let params_hash = hasher.finalize().to_hex().to_string();
        let output_hash = if self.scenario.target_kind == SharedSinkTargetKind::LocalFile {
            request.input.data_hash.clone()
        } else {
            blake3::hash(b"promotion-verdict").to_hex().to_string()
        };
        Ok(SinkResponse {
            receipt: ExecutionReceipt {
                provider: request.provider,
                provider_version: "1.0.0".to_string(),
                abi_version: PLUGIN_ABI_VERSION.to_string(),
                operation: request.endpoint,
                mode: ExecutionMode::SinkWrite,
                product_kind: None,
                artifact_fingerprint: None,
                manifest_fingerprint: None,
                policy_fingerprint: None,
                runtime_budget_identity: None,
                adapter_fingerprint: None,
                params_hash,
                input_schema_hash: None,
                input_data_hash: Some(request.input.data_hash),
                plan_hash: None,
                runner_hash: None,
                output_schema_hash: None,
                output_data_hash: Some(output_hash),
                capabilities_used: vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::ProcessSpawn,
                ],
                cache_decision: CacheDecision::NotEligible,
                cache_denial_reason: None,
                endpoint_ref: Some("redacted:MockPromoter:promote".to_string()),
                credential_ref_hash: None,
                idempotency_key: self.scenario.receipt_idempotency_key.clone(),
                transaction_ref: self.scenario.receipt_transaction_ref.clone(),
                status: self.scenario.receipt_status,
                diagnostics: Vec::new(),
                provenance_edges: Vec::new(),
            },
        })
    }
}

impl ProviderEndpointHost for FakePromotionHost {
    fn endpoint_policy(&self) -> ProviderEndpointPolicy {
        ProviderEndpointPolicy::new(
            AbiLimits {
                max_name_bytes: 128,
                max_parameters: 16,
                max_plan_depth: 32,
                max_plan_steps: 256,
                max_payload_bytes: 1024 * 1024,
                max_rows: 1000,
                max_endpoint_bytes: 512,
            },
            vec![
                ProviderCapability::SinkWrite,
                ProviderCapability::ProcessSpawn,
            ],
        )
    }

    fn endpoint_policy_for_provider(&self, _provider: &str) -> ProviderEndpointPolicy {
        self.endpoint_policy()
    }

    fn validate_transform_invocation(
        &self,
        _endpoint: &ProviderEndpointSpec,
        _params: &BTreeMap<String, AbiValue>,
    ) -> Result<(), ProviderHostError> {
        Ok(())
    }

    fn preferred_data_plane_format(
        &self,
        _provider: &str,
    ) -> seaglass_registry_model::DataPlaneFormat {
        seaglass_registry_model::DataPlaneFormat::Parquet
    }

    fn stream_host(&self) -> Option<&dyn seaglass_registry_model::ProviderEndpointStreamHost> {
        None
    }

    fn validate_source_invocation(
        &self,
        _endpoint: &ProviderEndpointSpec,
        _params: &BTreeMap<String, AbiValue>,
    ) -> Result<(), ProviderHostError> {
        Err(ProviderHostError::Configuration(
            "source unsupported".into(),
        ))
    }

    fn sink_facts(
        &self,
        _endpoint: &ProviderEndpointSpec,
        max_rows: u64,
        max_bytes: u64,
    ) -> Result<SharedSinkPolicyFacts, ProviderHostError> {
        let call = self.facts_calls.fetch_add(1, Ordering::SeqCst);
        let require_idempotency = if call >= 1 {
            self.scenario
                .second_require_idempotency
                .unwrap_or(self.scenario.require_idempotency)
        } else {
            self.scenario.require_idempotency
        };
        let idempotency_key = if call >= 1 && self.scenario.second_idempotency_key.is_some() {
            self.scenario.second_idempotency_key.clone()
        } else {
            self.scenario.plan_idempotency_key.clone()
        };
        Ok(SharedSinkPolicyFacts {
            target: SharedSinkTargetFacts {
                kind: self.scenario.target_kind,
                identity: "redacted:MockPromoter:promote".to_string(),
                authority_ref: Some("redacted:Host:authority".to_string()),
            },
            format: SharedSinkFormat::Parquet,
            write_mode: self.scenario.write_mode,
            allow_overwrite: self.scenario.allow_overwrite,
            require_idempotency,
            idempotency_key,
            supports_retry: false,
            timeout_millis: Some(5000),
            transaction_ref: self.scenario.transaction_ref.clone(),
            bounds: SharedSinkBoundsFacts {
                max_rows: Some(max_rows),
                max_bytes: Some(max_bytes),
            },
            accepted_schema_columns: Vec::new(),
            redaction_fields: Vec::new(),
        })
    }
}

fn promotion_endpoint() -> ProviderEndpointSpec {
    let mut params = BTreeMap::new();
    params.insert("batch_id".to_string(), "batch-2026-08-15".to_string());
    ProviderEndpointSpec::new(ProviderEndpointRequest {
        provider: "mock-promoter".to_string(),
        endpoint: "promote".to_string(),
        params,
    })
    .expect("valid endpoint spec")
}

fn sample_frame() -> polars::prelude::DataFrame {
    df!["id" => [1_i64, 2_i64], "code" => ["A1", "B2"]].expect("sample dataframe")
}

fn base_create_scenario() -> FakeSinkScenario {
    FakeSinkScenario {
        target_kind: SharedSinkTargetKind::ExternalProcess,
        declaration: PluginSinkDeclaration {
            mode: PluginSinkWriteMode::CreateOrOverwrite,
            supports_dry_run: true,
            requires_idempotency_key: true,
            supports_retry: false,
            supports_transactional_commit: false,
            supports_rollback: false,
            idempotency_key_scope: Some("batch".to_string()),
        },
        write_mode: SharedSinkWriteMode::Create,
        allow_overwrite: false,
        require_idempotency: true,
        plan_idempotency_key: Some("idem-batch-001".to_string()),
        second_require_idempotency: None,
        second_idempotency_key: None,
        transaction_ref: Some("txn:batch-001".to_string()),
        receipt_idempotency_key: Some("idem-batch-001".to_string()),
        receipt_transaction_ref: Some("txn:batch-001".to_string()),
        receipt_status: ExecutionReceiptStatus::Succeeded,
    }
}

#[test]
fn external_process_supports_authorized_write_modes_while_local_file_enforces_no_clobber_create() {
    let modes = [
        (
            SharedSinkWriteMode::Create,
            false,
            PluginSinkWriteMode::CreateOrOverwrite,
        ),
        (
            SharedSinkWriteMode::Overwrite,
            true,
            PluginSinkWriteMode::CreateOrOverwrite,
        ),
        (
            SharedSinkWriteMode::Upsert,
            false,
            PluginSinkWriteMode::IdempotentUpsert,
        ),
        (
            SharedSinkWriteMode::Append,
            false,
            PluginSinkWriteMode::AppendWithIdempotencyKey,
        ),
        (
            SharedSinkWriteMode::DryRun,
            false,
            PluginSinkWriteMode::DryRunOnly,
        ),
    ];

    let endpoint = promotion_endpoint();
    let frame = sample_frame();

    for (write_mode, allow_overwrite, decl_mode) in modes {
        let mut scenario = base_create_scenario();
        scenario.write_mode = write_mode;
        scenario.allow_overwrite = allow_overwrite;
        scenario.declaration.mode = decl_mode;
        if decl_mode == PluginSinkWriteMode::DryRunOnly {
            scenario.declaration.requires_idempotency_key = false;
            scenario.declaration.idempotency_key_scope = None;
            scenario.require_idempotency = false;
            scenario.plan_idempotency_key = None;
            scenario.receipt_idempotency_key = None;
        }
        let host = ProviderHostCapability(Arc::new(FakePromotionHost::new(scenario)));
        let plan = plan_sink(&endpoint, &host, 100, 1024 * 1024).expect("plan_sink succeeds");
        let receipt =
            write_sink_with_plan(&endpoint, &host, &frame, &plan).expect("write_sink succeeds");
        assert_eq!(receipt.status, ExecutionReceiptStatus::Succeeded);
    }

    // LocalFile still preserves strict no-clobber Create semantics.
    let mut local_overwrite = base_create_scenario();
    local_overwrite.target_kind = SharedSinkTargetKind::LocalFile;
    local_overwrite.write_mode = SharedSinkWriteMode::Overwrite;
    local_overwrite.allow_overwrite = true;
    local_overwrite.declaration.requires_idempotency_key = false;
    local_overwrite.require_idempotency = false;
    local_overwrite.plan_idempotency_key = None;
    local_overwrite.receipt_idempotency_key = None;
    let local_host = ProviderHostCapability(Arc::new(FakePromotionHost::new(local_overwrite)));
    let local_plan = plan_sink(&endpoint, &local_host, 100, 1024 * 1024).expect("local plan");
    let err = write_sink_with_plan(&endpoint, &local_host, &frame, &local_plan)
        .expect_err("LocalFile overwrite must be rejected fail-closed");
    assert!(
        matches!(err, ExecutorError::BoundaryViolation(_)),
        "expected BoundaryViolation, got {err:?}"
    );
}

#[test]
fn write_sink_rejects_toctou_drift_and_missing_empty_idempotency_key() {
    let endpoint = promotion_endpoint();
    let frame = sample_frame();

    // Missing/empty idempotency_key when require_idempotency = true fails closed.
    let mut blank_scenario = base_create_scenario();
    blank_scenario.plan_idempotency_key = Some("   ".to_string());
    let blank_host = ProviderHostCapability(Arc::new(FakePromotionHost::new(blank_scenario)));
    let err = plan_sink(&endpoint, &blank_host, 100, 1024 * 1024)
        .expect_err("blank idempotency_key must fail closed in plan_sink");
    assert!(matches!(err, ExecutorError::BoundaryViolation(_)));

    // Forged ExecutionSinkPlan with require_idempotency=true and idempotency_key=None fails closed.
    let good_host =
        ProviderHostCapability(Arc::new(FakePromotionHost::new(base_create_scenario())));
    let mut forged_plan = plan_sink(&endpoint, &good_host, 100, 1024 * 1024).expect("plan");
    forged_plan.idempotency_key = None;
    let err = write_sink_with_plan(&endpoint, &good_host, &frame, &forged_plan)
        .expect_err("missing plan.idempotency_key must fail closed");
    assert!(matches!(err, ExecutorError::BoundaryViolation(_)));

    // TOCTOU drift on idempotency_key between plan_sink and write_sink_with_plan fails closed.
    let mut key_drift = base_create_scenario();
    key_drift.second_idempotency_key = Some("idem-batch-999".to_string());
    let drift_host = ProviderHostCapability(Arc::new(FakePromotionHost::new(key_drift)));
    let plan = plan_sink(&endpoint, &drift_host, 100, 1024 * 1024).expect("initial plan");
    let err = write_sink_with_plan(&endpoint, &drift_host, &frame, &plan)
        .expect_err("TOCTOU idempotency_key drift must fail closed");
    assert!(matches!(err, ExecutorError::BoundaryViolation(_)));

    // TOCTOU drift on require_idempotency between plan_sink and write_sink_with_plan fails closed.
    let mut flag_drift = base_create_scenario();
    flag_drift.second_require_idempotency = Some(false);
    let flag_host = ProviderHostCapability(Arc::new(FakePromotionHost::new(flag_drift)));
    let plan = plan_sink(&endpoint, &flag_host, 100, 1024 * 1024).expect("initial plan");
    let err = write_sink_with_plan(&endpoint, &flag_host, &frame, &plan)
        .expect_err("TOCTOU require_idempotency drift must fail closed");
    assert!(matches!(err, ExecutorError::BoundaryViolation(_)));
}

#[test]
fn write_sink_rejects_missing_or_mismatched_receipt_idempotency_key_and_retains_receipt() {
    let endpoint = promotion_endpoint();
    let frame = sample_frame();

    for (label, require_idempotency, receipt_key) in [
        ("required_missing", true, None),
        (
            "required_mismatch",
            true,
            Some("idem-wrong-key".to_string()),
        ),
        (
            "optional_plan_key_mismatch",
            false,
            Some("idem-other".to_string()),
        ),
    ] {
        let mut scenario = base_create_scenario();
        scenario.require_idempotency = require_idempotency;
        if !require_idempotency {
            scenario.declaration.requires_idempotency_key = false;
        }
        scenario.receipt_idempotency_key = receipt_key.clone();
        let host = ProviderHostCapability(Arc::new(FakePromotionHost::new(scenario)));

        let mut pipeline = Pipeline::default();
        pipeline.io = IoConfig {
            output: OutputEndpoint::Provider(endpoint.clone()),
            ..IoConfig::default()
        };
        let options = ExecutionOptions {
            execution_timestamp: Some(
                chrono::Utc
                    .with_ymd_and_hms(2026, 8, 15, 12, 0, 0)
                    .single()
                    .expect("valid timestamp"),
            ),
            provider_host: Some(host),
            ..ExecutionOptions::default()
        };

        let err =
            execute_pipeline_with_failure_receipt(&mut pipeline, Some(frame.clone()), options)
                .expect_err("mismatched/missing receipt idempotency_key must fail closed");
        let ExecutionFailureReceiptError::Failure(failure) = err else {
            panic!("{label}: expected ExecutionFailureReceiptError::Failure, got {err:?}");
        };
        assert_eq!(failure.receipt.failed_phase, "sink", "{label}");
        assert!(
            failure.error.contains("idempotency_key"),
            "{label}: error should mention idempotency_key: {}",
            failure.error
        );
        assert_eq!(
            failure.receipt.provider_sinks.len(),
            1,
            "{label}: provider sink receipt must be retained in failure audit receipt"
        );
        assert_eq!(
            failure.receipt.provider_sinks[0].idempotency_key, receipt_key,
            "{label}"
        );
        assert_eq!(
            failure.receipt.provider_sinks[0].transaction_ref.as_deref(),
            Some("txn:batch-001"),
            "{label}"
        );
    }
}
