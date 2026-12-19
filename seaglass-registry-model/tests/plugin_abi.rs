#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::underscore_in_module_filename,
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        reason = "plugin ABI integration tests import concrete ABI values across root and owner surfaces"
    )
)]
// Plugin trust tests carry the artifact-signature admission boundary.
// r[verify plugin-system.artifact-ed25519-verification]
// r[verify plugin-system.artifact-ed25519-verification.scenario.authority]
// r[verify plugin-system.artifact-ed25519-verification.scenario.denied]
// r[verify plugin-system.artifact-ed25519-verification.scenario.non-claim]
// r[verify plugin-system.artifact-ed25519-verification.scenario.source-blocked]
// r[verify plugin-system.artifact-ed25519-verification.scenario.tampered]
// r[verify plugin-system.artifact-ed25519-verification.scenario.valid]

use seaglass_registry_model::{
    admit_host_capabilities, admit_locked_plugin, admit_plugin_policy_profile_request,
    artifact_blake3_hex, build_plugin_observability_event, build_plugin_permission_diff,
    build_plugin_sink_receipt_correlation, builtin_plugin_policy_profiles,
    classify_plugin_endpoint_schema_evolution, classify_plugin_schema_evolution,
    classify_plugin_sensitive_value, comparable_plugin_replay_receipt, default_abi_version_policy,
    default_plugin_compatibility_matrix, evaluate_abi_version, evaluate_plugin_dynamic_phase,
    evaluate_plugin_lifecycle_transition, evaluate_plugin_permission_review,
    evaluate_plugin_provenance, evaluate_plugin_replay, evaluate_plugin_rollback,
    evaluate_plugin_sandbox_promotion, evaluate_plugin_schema_upgrade, evaluate_plugin_trust,
    manifest_blake3_hex, migrate_manifest_abi_version, operation_metadata_from_registry_metadata,
    plugin_dynamic_phase_definitions, plugin_endpoint_identity, plugin_lifecycle_evidence,
    plugin_policy_profile_fingerprint, plugin_policy_profile_report, redact_plugin_sensitive_value,
    redaction_safe_observability_label, redaction_safe_observability_text,
    render_plugin_catalog_detail, render_plugin_catalog_list_item,
    render_plugin_compatibility_docs_rows, render_plugin_dynamic_phase_status_rows,
    render_plugin_permission_diff_text, render_plugin_provenance_summary, render_plugin_surface,
    render_sandbox_abuse_diagnostic, required_plugin_sandbox_abuse_classes,
    runtime_budget_policy_identity, summarize_plugin_observability,
    validate_and_lower_declarative_plan, validate_and_lower_declarative_plan_with_schema,
    validate_capabilities, validate_data_plane_payload, validate_host_manifest_bounds,
    validate_host_parameter_bounds, validate_host_payload_bounds, validate_host_plan_bounds,
    validate_lifecycle_allows_admission, validate_manifest_matches_lockfile,
    validate_materialized_run_admission, validate_parameter_schema, validate_plugin_catalog_entry,
    validate_plugin_compatibility_matrix, validate_plugin_install_record, validate_plugin_manifest,
    validate_plugin_policy_profile, validate_plugin_sandbox_abuse_fixtures,
    validate_plugin_secret_handle, validate_plugin_secret_resolution,
    validate_plugin_sink_declaration, validate_plugin_value_bounds, validate_runtime_budgets,
    validate_transform_plan, verify_locked_artifact_hash, AbiDataType, AbiErrorCode, AbiLimits,
    AbiParameterMap, AbiValue, AbiVersionSupportState, CacheDecision, DataPlaneFormat,
    DataPlanePayload, DeclarativePluginRuntimePolicy, EndpointMetadata, EndpointMode,
    ExecutionMode, ExecutionReceipt, ExecutionReceiptStatus, FieldSchema, HostCapabilityAdmission,
    HostLoweredTransformPlanOp, HostPluginPolicy, MaterializedRunPolicy, OperationMetadata,
    ParameterDef, ParameterField, ParameterSchema, ParameterType, ParameterValueType, PlanRequest,
    PlanResponse, PluginArtifactFacts, PluginArtifactLock, PluginBuildProvenance,
    PluginCatalogCompatibilityState, PluginCatalogEntry, PluginCatalogSupportStatus,
    PluginCommandLimits, PluginCompatibilityAxis, PluginCompatibilityMatrixEntry,
    PluginCompatibilitySupportState, PluginDynamicLoadingPhase, PluginDynamicPhaseEvidence,
    PluginDynamicPhaseRequest, PluginDynamicPhaseStatus, PluginInstallAdmission,
    PluginInstallRecord, PluginLicenseSummary, PluginLifecycleAction, PluginLifecycleState,
    PluginManifest, PluginObservabilityEventKind, PluginObservabilityFacts,
    PluginPermissionChangeKind, PluginPermissionFacts, PluginPermissionField,
    PluginPermissionReviewApproval, PluginPolicyProfileName, PluginProvenance,
    PluginProvenanceDecisionState, PluginProvenancePolicy, PluginRenderedSurfaceKind,
    PluginReplayEvidence, PluginReplayInputEvidence, PluginReproducibilityState,
    PluginRevocationState, PluginRollbackRequest, PluginRuntimeBudgets, PluginSandboxAbuseFixture,
    PluginSandboxExpectedOutcome, PluginSandboxPromotionEvidence, PluginSbomDependency,
    PluginSchemaChangeClass, PluginSchemaCompatibilityState, PluginSchemaUpgradeApproval,
    PluginSecretHandle, PluginSecretResolutionAdmission, PluginSensitiveValueClass,
    PluginSignatureLock, PluginSignatureState, PluginSinkAttemptKind, PluginSinkAttemptOutcome,
    PluginSinkDeclaration, PluginSinkReceiptFacts, PluginSinkWriteMode, PluginSourceProvenance,
    PluginSupplyChainEvidence, PluginTrustDecisionState, PluginTrustEvidence,
    PluginVulnerabilityScan, PluginVulnerabilityScanState, ProductKind, ProductSupportStatus,
    ProviderAdapterKind, ProviderCapability, ProviderMetadata, TableSchema, TableSchemaRef,
    TransformPlan, TransformPlanOp, TransformPlanOpKind, TransformPlanStep, TransformationMetadata,
    ValidateRequest, ValidateResponse, DEPRECATED_PLUGIN_ABI_VERSION, PLUGIN_ABI_VERSION,
    REMOVED_PLUGIN_ABI_VERSION,
};
use std::collections::BTreeMap;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn test_error(error: impl std::fmt::Debug) -> std::io::Error {
    std::io::Error::other(format!("{error:?}"))
}

const TEST_SMALL_CHAIN_LIMIT: u32 = 1;
const TEST_SMALL_NESTING_LIMIT: u32 = 2;
const TEST_SMALL_BATCH_LIMIT: u32 = 1;
const TEST_TIMEOUT_MS: u32 = 1_000;
const TEST_FUEL_UNITS: u64 = 10_000;
const TEST_MEMORY_BYTES: u64 = 1_048_576;
const TEST_OUTPUT_BYTES: u64 = 65_536;
const TEST_HOST_TINY_NAME_BYTES: u32 = 8;
const TEST_HOST_TINY_LIMIT: u32 = 1;
const TEST_HOST_TINY_BYTE_LIMIT: u64 = 1;
const TEST_OVER_LIMIT_COUNT: u64 = 2;

fn provider() -> ProviderMetadata {
    ProviderMetadata {
        name: "builtin".to_string(),
        version: "1.0.0".to_string(),
        display_name: "Built-ins".to_string(),
        description: "Static built-in transformations".to_string(),
        adapter: ProviderAdapterKind::StaticNative,
        capabilities: vec![ProviderCapability::PureTransformPlan],
    }
}

fn rename_schema() -> ParameterSchema {
    ParameterSchema {
        fields: vec![
            ParameterField {
                name: "from".to_string(),
                value_type: ParameterValueType::Column,
                required: true,
                description: "Source column".to_string(),
                default_value: None,
            },
            ParameterField {
                name: "to".to_string(),
                value_type: ParameterValueType::String,
                required: true,
                description: "Destination column".to_string(),
                default_value: Some(AbiValue::String("renamed".to_string())),
            },
        ],
        allow_extra: false,
    }
}

fn input_schema() -> TableSchema {
    TableSchema {
        fields: vec![FieldSchema {
            name: "old".to_string(),
            data_type: AbiDataType::Utf8,
            nullable: false,
        }],
    }
}

fn standard_limits() -> AbiLimits {
    AbiLimits {
        max_name_bytes: 128,
        max_parameters: 32,
        max_plan_depth: 16,
        max_plan_steps: 256,
        max_payload_bytes: 1_048_576,
        max_rows: 10_000,
        max_endpoint_bytes: 512,
    }
}

fn host_limit_fixture() -> AbiLimits {
    AbiLimits {
        max_name_bytes: TEST_HOST_TINY_NAME_BYTES,
        max_parameters: TEST_HOST_TINY_LIMIT,
        max_plan_depth: TEST_HOST_TINY_LIMIT,
        max_plan_steps: TEST_HOST_TINY_LIMIT,
        max_payload_bytes: TEST_HOST_TINY_BYTE_LIMIT,
        max_rows: TEST_HOST_TINY_BYTE_LIMIT,
        max_endpoint_bytes: TEST_HOST_TINY_NAME_BYTES,
    }
}

fn sample_manifest() -> PluginManifest {
    PluginManifest {
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        provider: provider(),
        operations: vec![OperationMetadata {
            name: "rename_column".to_string(),
            display_name: "Rename column".to_string(),
            description: "Rename one column".to_string(),
            parameter_schema: rename_schema(),
            input_schema: TableSchemaRef::Any,
            output_schema: TableSchemaRef::SameAsInput,
            capabilities: vec![ProviderCapability::PureTransformPlan],
            deterministic: true,
        }],
        source_endpoints: vec![EndpointMetadata {
            name: "local_parquet".to_string(),
            mode: EndpointMode::Source,
            display_name: "Local Parquet".to_string(),
            description: "Read a host-approved Parquet artifact".to_string(),
            parameter_schema: ParameterSchema {
                fields: vec![ParameterField {
                    name: "artifact_ref".to_string(),
                    value_type: ParameterValueType::String,
                    required: true,
                    description: "Host-approved artifact reference".to_string(),
                    default_value: None,
                }],
                allow_extra: false,
            },
            table_schema: TableSchemaRef::HostRef("input".to_string()),
            capabilities: vec![ProviderCapability::SourceRead],
            sink_declaration: None,
        }],
        sink_endpoints: vec![],
        transform_endpoints: vec![],
    }
}

#[test]
fn endpoint_metadata_roundtrips_sink_declaration() -> TestResult {
    let declaration = PluginSinkDeclaration {
        mode: PluginSinkWriteMode::AppendWithIdempotencyKey,
        supports_dry_run: true,
        requires_idempotency_key: true,
        supports_retry: true,
        supports_transactional_commit: false,
        supports_rollback: false,
        idempotency_key_scope: Some("fixture-scope".to_string()),
    };
    let endpoint = EndpointMetadata {
        name: "write_fixture".to_string(),
        mode: EndpointMode::Sink,
        display_name: "Write fixture".to_string(),
        description: "Fixture sink endpoint".to_string(),
        parameter_schema: ParameterSchema {
            fields: Vec::new(),
            allow_extra: false,
        },
        table_schema: TableSchemaRef::Any,
        capabilities: vec![ProviderCapability::SinkWrite],
        sink_declaration: Some(declaration.clone()),
    };

    let json = serde_json::to_string(&endpoint)?;
    let parsed: EndpointMetadata = serde_json::from_str(&json)?;

    assert_eq!(parsed.sink_declaration, Some(declaration));
    assert_eq!(parsed.mode, EndpointMode::Sink);
    Ok(())
}

const LOCK_POLICY_FINGERPRINT: &str = "policy:declarative-plan-only:v1";
const LOCK_RUNTIME_BUDGET_IDENTITY: &str = "plugin-runtime-budget-policy:blake3:test-budget";
const LOCK_SIGNATURE_IDENTITY: &str = "sigstore:signature-fixture";
const LOCK_SIGNING_KEY_IDENTITY: &str = "sigstore:key-fixture";
const LOCK_ARTIFACT_BYTES: &[u8] = b"fixture plugin artifact bytes";
const PROVENANCE_MAX_SCAN_AGE_DAYS: u32 = 7;
const PROVENANCE_STALE_SCAN_AGE_DAYS: u32 = 30;

fn locked_manifest(capabilities: Vec<ProviderCapability>) -> PluginManifest {
    PluginManifest {
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        provider: ProviderMetadata {
            name: "example-declarative-provider".to_string(),
            version: "0.1.0".to_string(),
            display_name: "Example declarative provider".to_string(),
            description: "Lockfile fixture provider".to_string(),
            adapter: ProviderAdapterKind::ExtismWasm,
            capabilities,
        },
        operations: Vec::new(),
        source_endpoints: Vec::new(),
        sink_endpoints: Vec::new(),
        transform_endpoints: Vec::new(),
    }
}

fn locked_record(hash: String) -> PluginInstallRecord {
    let manifest = locked_manifest(vec![ProviderCapability::PureTransformPlan]);
    debug_assert_eq!(manifest.abi_version, PLUGIN_ABI_VERSION);
    let manifest_hash_result = manifest_blake3_hex(&manifest);
    assert!(manifest_hash_result.is_ok(), "fixture manifest must hash");
    let manifest_blake3_hash = match manifest_hash_result {
        Ok(value) => value,
        Err(_) => String::new(),
    };
    PluginInstallRecord {
        provider_name: "example-declarative-provider".to_string(),
        provider_version: "0.1.0".to_string(),
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        artifact: PluginArtifactLock {
            reference: "host://plugins/example-declarative-provider.wasm".to_string(),
            blake3_hash: hash,
        },
        manifest_blake3_hash,
        allowed_capabilities: vec![ProviderCapability::PureTransformPlan],
        policy_fingerprint: LOCK_POLICY_FINGERPRINT.to_string(),
        runtime_budget_identity: LOCK_RUNTIME_BUDGET_IDENTITY.to_string(),
        product_kind: ProductKind::DeclarativeTransformPlanProvider,
        adapter: ProviderAdapterKind::ExtismWasm,
        signature: PluginSignatureLock {
            identity: LOCK_SIGNATURE_IDENTITY.to_string(),
            signing_key_identity: LOCK_SIGNING_KEY_IDENTITY.to_string(),
            state: PluginSignatureState::Verified,
        },
        support_status: ProductSupportStatus::Staged,
        revocation_state: PluginRevocationState::Active,
        lifecycle_state: PluginLifecycleState::Active,
        provenance: Some(PluginProvenance {
            source: Some("local fixture".to_string()),
            signer: Some(LOCK_SIGNING_KEY_IDENTITY.to_string()),
            signature_ref: Some(LOCK_SIGNATURE_IDENTITY.to_string()),
            build_id: Some("fixture-build".to_string()),
        }),
        owner: "plugin-system".to_string(),
        review_notes: "BLAKE3 remains mandatory even with provenance".to_string(),
    }
}

#[test]
fn plugin_manifest_serializes_to_stable_golden_json() -> TestResult {
    let json = serde_json::to_string_pretty(&sample_manifest())?;

    assert_eq!(
        json,
        include_str!("golden/plugin_manifest_v1.json").trim_end()
    );
    Ok(())
}

#[test]
fn abi_version_policy_classifies_current_deprecated_removed_and_future_versions() {
    let policy = default_abi_version_policy();
    let cases = [
        (
            PLUGIN_ABI_VERSION,
            AbiVersionSupportState::Current,
            true,
            None,
        ),
        (
            DEPRECATED_PLUGIN_ABI_VERSION,
            AbiVersionSupportState::Deprecated,
            true,
            Some("abi_version_deprecated"),
        ),
        (
            REMOVED_PLUGIN_ABI_VERSION,
            AbiVersionSupportState::Removed,
            false,
            Some("abi_version_removed"),
        ),
        (
            "seaglass.plugin-abi.v2",
            AbiVersionSupportState::FutureUnknown,
            false,
            Some("abi_version_future_unknown"),
        ),
        (
            "seaglass.plugin-abi.v0.1",
            AbiVersionSupportState::Malformed,
            false,
            Some("abi_version_malformed"),
        ),
    ];

    for (version, state, accepted, code) in cases {
        let decision = evaluate_abi_version(version, &policy);
        assert_eq!(decision.state, state);
        assert_eq!(decision.accepted, accepted);
        if let Some(code) = code {
            assert_eq!(decision.diagnostics[0].code, code);
            assert!(!decision.diagnostics[0].next_step.is_empty());
        } else {
            assert!(decision.diagnostics.is_empty());
        }
    }
}

#[test]
fn abi_manifest_migration_is_deterministic_and_rejects_unsupported_sources() -> TestResult {
    let mut policy = default_abi_version_policy();
    policy
        .compatible
        .push(DEPRECATED_PLUGIN_ABI_VERSION.to_string());
    let mut legacy = sample_manifest();
    legacy.abi_version = DEPRECATED_PLUGIN_ABI_VERSION.to_string();

    let first =
        migrate_manifest_abi_version(&legacy, PLUGIN_ABI_VERSION, &policy).map_err(test_error)?;
    let second =
        migrate_manifest_abi_version(&legacy, PLUGIN_ABI_VERSION, &policy).map_err(test_error)?;

    assert_eq!(first, second);
    assert_eq!(first.abi_version, PLUGIN_ABI_VERSION);
    assert_eq!(first.provider, legacy.provider);

    let mut removed = sample_manifest();
    removed.abi_version = REMOVED_PLUGIN_ABI_VERSION.to_string();
    let error = migrate_manifest_abi_version(&removed, PLUGIN_ABI_VERSION, &policy)
        .expect_err("removed ABI versions must not migrate silently");
    assert_eq!(error.code, "abi_version_removed");
    Ok(())
}

#[test]
fn plugin_install_lockfile_accepts_matching_hash_policy_and_manifest() {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let record = locked_record(hash.clone());
    let manifest = locked_manifest(vec![ProviderCapability::PureTransformPlan]);

    assert!(validate_plugin_install_record(&record).is_ok());
    assert!(verify_locked_artifact_hash(&record, &hash).is_ok());
    assert!(validate_manifest_matches_lockfile(&record, &manifest).is_ok());
    assert!(admit_locked_plugin(PluginInstallAdmission {
        record: &record,
        manifest: &manifest,
        artifact: PluginArtifactFacts { blake3_hash: &hash },
        expected_policy_fingerprint: LOCK_POLICY_FINGERPRINT,
    })
    .is_ok());
}

#[test]
fn plugin_install_lockfile_rejects_missing_hash() {
    let mut record = locked_record(String::new());
    record.artifact.reference = "host://plugins/example-declarative-provider.wasm".to_string();

    let error = validate_plugin_install_record(&record).expect_err("missing hash must fail");

    assert_eq!(error.code, AbiErrorCode::InvalidManifest);
    assert!(error.message.contains("BLAKE3"));
}

#[test]
fn plugin_install_lockfile_rejects_hash_mismatch_before_load() {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let wrong_hash = artifact_blake3_hex(b"different artifact bytes");
    let record = locked_record(hash);

    let error = verify_locked_artifact_hash(&record, &wrong_hash)
        .expect_err("hash mismatch must fail before load");

    assert_eq!(error.code, AbiErrorCode::InvalidManifest);
    assert!(error.message.contains("hash does not match"));
}

#[test]
fn plugin_install_lockfile_rejects_capability_escalation() {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let record = locked_record(hash.clone());
    let manifest = locked_manifest(vec![
        ProviderCapability::PureTransformPlan,
        ProviderCapability::Network,
    ]);

    let error = admit_locked_plugin(PluginInstallAdmission {
        record: &record,
        manifest: &manifest,
        artifact: PluginArtifactFacts { blake3_hash: &hash },
        expected_policy_fingerprint: LOCK_POLICY_FINGERPRINT,
    })
    .expect_err("capability escalation must fail before execution");

    assert_eq!(error.code, AbiErrorCode::CapabilityDenied);
    assert!(error.message.contains("Network"));
}

#[test]
fn plugin_install_lockfile_provenance_does_not_replace_content_hash() {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let wrong_hash = artifact_blake3_hex(b"wrong bytes with valid provenance");
    let record = locked_record(hash);
    let manifest = locked_manifest(vec![ProviderCapability::PureTransformPlan]);

    assert!(record.provenance.is_some());
    let error = admit_locked_plugin(PluginInstallAdmission {
        record: &record,
        manifest: &manifest,
        artifact: PluginArtifactFacts {
            blake3_hash: &wrong_hash,
        },
        expected_policy_fingerprint: LOCK_POLICY_FINGERPRINT,
    })
    .expect_err("provenance must not bypass BLAKE3 mismatch");

    assert_eq!(error.code, AbiErrorCode::InvalidManifest);
    assert!(error.message.contains("hash does not match"));
}

#[test]
fn plugin_trust_evaluator_admits_complete_evidence() -> TestResult {
    let artifact_hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let record = locked_record(artifact_hash.clone());
    let manifest = locked_manifest(vec![ProviderCapability::PureTransformPlan]);
    let manifest_hash = manifest_blake3_hex(&manifest).map_err(test_error)?;

    let decision = evaluate_plugin_trust(trust_evidence(
        &record,
        &manifest,
        ArtifactHash(&artifact_hash),
        ManifestHash(&manifest_hash),
    ));

    assert_eq!(decision.state, PluginTrustDecisionState::Admitted);
    assert!(decision.admitted);
    assert!(decision.diagnostics.is_empty());
    Ok(())
}

#[test]
fn plugin_trust_evaluator_rejects_unsigned_tampered_revoked_and_policy_drift() -> TestResult {
    let artifact_hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let wrong_hash = artifact_blake3_hex(b"tampered fixture artifact bytes");
    let record = locked_record(artifact_hash.clone());
    let manifest = locked_manifest(vec![ProviderCapability::PureTransformPlan]);
    let manifest_hash = manifest_blake3_hex(&manifest).map_err(test_error)?;

    let unsigned = evaluate_plugin_trust(PluginTrustEvidence {
        signature_state: PluginSignatureState::Missing,
        ..trust_evidence(
            &record,
            &manifest,
            ArtifactHash(&artifact_hash),
            ManifestHash(&manifest_hash),
        )
    });
    assert_eq!(unsigned.state, PluginTrustDecisionState::Unsigned);
    assert!(!unsigned.admitted);

    let tampered = evaluate_plugin_trust(PluginTrustEvidence {
        artifact: PluginArtifactFacts {
            blake3_hash: &wrong_hash,
        },
        ..trust_evidence(
            &record,
            &manifest,
            ArtifactHash(&artifact_hash),
            ManifestHash(&manifest_hash),
        )
    });
    assert_eq!(tampered.state, PluginTrustDecisionState::Tampered);
    assert!(!tampered.admitted);

    let revoked = evaluate_plugin_trust(PluginTrustEvidence {
        revocation_state: PluginRevocationState::Revoked,
        ..trust_evidence(
            &record,
            &manifest,
            ArtifactHash(&artifact_hash),
            ManifestHash(&manifest_hash),
        )
    });
    assert_eq!(revoked.state, PluginTrustDecisionState::Revoked);
    assert!(!revoked.admitted);

    let policy_mismatch = evaluate_plugin_trust(PluginTrustEvidence {
        expected_policy_fingerprint: "policy:changed:v1",
        ..trust_evidence(
            &record,
            &manifest,
            ArtifactHash(&artifact_hash),
            ManifestHash(&manifest_hash),
        )
    });
    assert_eq!(
        policy_mismatch.state,
        PluginTrustDecisionState::PolicyMismatch
    );
    assert!(!policy_mismatch.admitted);
    Ok(())
}

#[test]
fn plugin_trust_evaluator_requires_update_review_for_changed_lockfile_identity() -> TestResult {
    let artifact_hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let previous = locked_record(artifact_hash.clone());
    let mut proposed = previous.clone();
    let mut proposed_manifest = locked_manifest(vec![ProviderCapability::PureTransformPlan]);
    proposed.provider_version = "0.2.0".to_string();
    proposed_manifest.provider.version = proposed.provider_version.clone();
    proposed.manifest_blake3_hash = manifest_blake3_hex(&proposed_manifest).map_err(test_error)?;
    let proposed_manifest_hash = proposed.manifest_blake3_hash.clone();

    let decision = evaluate_plugin_trust(PluginTrustEvidence {
        previous_record: Some(&previous),
        ..trust_evidence(
            &proposed,
            &proposed_manifest,
            ArtifactHash(&artifact_hash),
            ManifestHash(&proposed_manifest_hash),
        )
    });

    assert_eq!(
        decision.state,
        PluginTrustDecisionState::UpdateReviewRequired
    );
    assert!(!decision.admitted);
    assert!(decision.diagnostics[0].next_step.contains("previous"));
    Ok(())
}

struct ArtifactHash<'a>(&'a str);
struct ManifestHash<'a>(&'a str);

fn trust_evidence<'a>(
    record: &'a PluginInstallRecord,
    manifest: &'a PluginManifest,
    artifact_hash: ArtifactHash<'a>,
    manifest_hash: ManifestHash<'a>,
) -> PluginTrustEvidence<'a> {
    PluginTrustEvidence {
        record,
        manifest,
        artifact: PluginArtifactFacts {
            blake3_hash: artifact_hash.0,
        },
        manifest_blake3_hash: manifest_hash.0,
        expected_policy_fingerprint: LOCK_POLICY_FINGERPRINT,
        runtime_budget_identity: LOCK_RUNTIME_BUDGET_IDENTITY,
        signature_identity: LOCK_SIGNATURE_IDENTITY,
        signing_key_identity: LOCK_SIGNING_KEY_IDENTITY,
        signature_state: PluginSignatureState::Verified,
        revocation_state: PluginRevocationState::Active,
        previous_record: None,
    }
}

fn promoted_provenance_policy() -> PluginProvenancePolicy {
    PluginProvenancePolicy {
        require_provenance: true,
        require_reproducible_build: true,
        allowed_licenses: vec!["Apache-2.0".to_string(), "MIT".to_string()],
        denied_licenses: vec!["GPL-3.0".to_string()],
        max_scan_age_days: Some(PROVENANCE_MAX_SCAN_AGE_DAYS),
        deny_vulnerabilities: true,
    }
}

fn table_schema(fields: Vec<(&str, AbiDataType, bool)>) -> TableSchema {
    TableSchema {
        fields: fields
            .into_iter()
            .map(|(name, data_type, nullable)| FieldSchema {
                name: name.to_string(),
                data_type,
                nullable,
            })
            .collect(),
    }
}

fn catalog_entry() -> PluginCatalogEntry {
    PluginCatalogEntry {
        provider_name: "example-declarative-provider".to_string(),
        provider_version: "0.1.0".to_string(),
        display_name: "Example declarative provider".to_string(),
        description: "Metadata-only example provider".to_string(),
        product_kind: ProductKind::DeclarativeTransformPlanProvider,
        support_status: PluginCatalogSupportStatus::Staged,
        capabilities: vec![ProviderCapability::PureTransformPlan],
        endpoint_summary: Vec::new(),
        provenance_summary: Some(render_plugin_provenance_summary(&supply_chain_evidence())),
        documentation_links: vec!["docs/plugin-system-status.md".to_string()],
        examples: vec!["rename column example".to_string()],
        compatibility: PluginCatalogCompatibilityState::Compatible,
        risk_labels: vec!["no_authority".to_string()],
        install_prerequisites: vec!["trust review".to_string()],
        artifact_reference: None,
    }
}

fn supply_chain_evidence() -> PluginSupplyChainEvidence {
    PluginSupplyChainEvidence {
        source: PluginSourceProvenance {
            repository: "https://github.com/example/plugin".to_string(),
            revision: "commit:abc123".to_string(),
            source_fingerprint: artifact_blake3_hex(b"source tree"),
        },
        build: PluginBuildProvenance {
            build_system: "nix".to_string(),
            builder_identity: "builder:ci".to_string(),
            build_id: "build:abc123".to_string(),
            reproducibility: PluginReproducibilityState::Reproducible,
        },
        dependencies: vec![PluginSbomDependency {
            name: "serde".to_string(),
            version: "1.0".to_string(),
            license: "MIT".to_string(),
            package_ref: "pkg:cargo/serde@1.0".to_string(),
        }],
        licenses: PluginLicenseSummary {
            declared_licenses: vec!["Apache-2.0".to_string(), "MIT".to_string()],
            unknown_license_count: 0,
        },
        vulnerability_scan: PluginVulnerabilityScan {
            state: PluginVulnerabilityScanState::Clean,
            scanner: "cargo-audit".to_string(),
            scan_fingerprint: artifact_blake3_hex(b"scan report"),
            scan_age_days: Some(PROVENANCE_MAX_SCAN_AGE_DAYS),
        },
        attestation_fingerprint: artifact_blake3_hex(b"attestation"),
        generated_at: "2026-06-30T00:00:00Z".to_string(),
    }
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_lifecycle_transitions_are_explicit_and_preserve_evidence() {
    let evidence = plugin_lifecycle_evidence(
        &["receipt:incident-1"],
        &["plugin_trust_tampered"],
        Some("0.2.0"),
        None,
        None,
    );

    let quarantine = evaluate_plugin_lifecycle_transition(
        PluginLifecycleState::Active,
        PluginLifecycleAction::Quarantine,
        evidence.clone(),
    );
    assert!(quarantine.accepted);
    assert_eq!(quarantine.to, PluginLifecycleState::Quarantined);
    assert_eq!(quarantine.evidence, evidence);

    let denied = evaluate_plugin_lifecycle_transition(
        PluginLifecycleState::Active,
        PluginLifecycleAction::CompleteRollback,
        quarantine.evidence,
    );
    assert!(!denied.accepted);
    assert_eq!(denied.to, PluginLifecycleState::Active);
    assert!(denied
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_lifecycle_transition_denied"));
}

#[test]
fn plugin_lifecycle_denies_quarantined_and_revoked_admission() {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let mut quarantined = locked_record(hash.clone());
    let manifest = locked_manifest(vec![ProviderCapability::PureTransformPlan]);
    quarantined.lifecycle_state = PluginLifecycleState::Quarantined;

    let quarantine_error = validate_lifecycle_allows_admission(quarantined.lifecycle_state)
        .expect_err("quarantine must block admission");
    assert!(quarantine_error.message.contains("quarantined"));

    let admission_error = admit_locked_plugin(PluginInstallAdmission {
        record: &quarantined,
        manifest: &manifest,
        artifact: PluginArtifactFacts { blake3_hash: &hash },
        expected_policy_fingerprint: LOCK_POLICY_FINGERPRINT,
    })
    .expect_err("quarantined plugins must not execute");
    assert!(admission_error
        .message
        .contains("plugin_lifecycle_quarantined"));

    let mut revoked = quarantined;
    revoked.lifecycle_state = PluginLifecycleState::Revoked;
    let revoked_error = validate_lifecycle_allows_admission(revoked.lifecycle_state)
        .expect_err("revoked plugins must block admission");
    assert!(revoked_error.message.contains("revoked"));
}

#[test]
fn plugin_rollback_restores_previous_trusted_lockfile_with_evidence() -> TestResult {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let target = locked_record(hash.clone());
    let manifest = locked_manifest(vec![ProviderCapability::PureTransformPlan]);
    let manifest_hash = manifest_blake3_hex(&manifest).map_err(test_error)?;
    let target_trust = evaluate_plugin_trust(trust_evidence(
        &target,
        &manifest,
        ArtifactHash(&hash),
        ManifestHash(&manifest_hash),
    ));
    let mut current = target.clone();
    current.provider_version = "0.2.0".to_string();
    current.lifecycle_state = PluginLifecycleState::Quarantined;

    let rollback = evaluate_plugin_rollback(PluginRollbackRequest {
        current_record: &current,
        target_record: &target,
        target_trust: &target_trust,
        rollback_allowed: true,
        rollback_correlation_id: "rollback:incident-1",
        preserved_receipt_ids: &["receipt:incident-1"],
        preserved_diagnostic_codes: &["plugin_lifecycle_quarantined"],
    });

    assert!(rollback.eligible);
    assert_eq!(rollback.target_state, PluginLifecycleState::RolledBack);
    assert_eq!(
        rollback.evidence.previous_provider_version.as_deref(),
        Some("0.2.0")
    );
    assert_eq!(
        rollback.evidence.restored_provider_version.as_deref(),
        Some("0.1.0")
    );
    Ok(())
}

#[test]
fn plugin_rollback_fails_closed_for_untrusted_target_or_missing_evidence() -> TestResult {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let target = locked_record(hash.clone());
    let manifest = locked_manifest(vec![ProviderCapability::PureTransformPlan]);
    let manifest_hash = manifest_blake3_hex(&manifest).map_err(test_error)?;
    let untrusted_target = evaluate_plugin_trust(PluginTrustEvidence {
        signature_state: PluginSignatureState::Missing,
        ..trust_evidence(
            &target,
            &manifest,
            ArtifactHash(&hash),
            ManifestHash(&manifest_hash),
        )
    });
    let mut current = target.clone();
    current.provider_version = "0.2.0".to_string();
    current.lifecycle_state = PluginLifecycleState::Quarantined;

    let untrusted = evaluate_plugin_rollback(PluginRollbackRequest {
        current_record: &current,
        target_record: &target,
        target_trust: &untrusted_target,
        rollback_allowed: true,
        rollback_correlation_id: "rollback:incident-1",
        preserved_receipt_ids: &["receipt:incident-1"],
        preserved_diagnostic_codes: &["plugin_lifecycle_quarantined"],
    });
    assert!(!untrusted.eligible);
    assert!(untrusted
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_rollback_target_untrusted"));

    let trusted_target = evaluate_plugin_trust(trust_evidence(
        &target,
        &manifest,
        ArtifactHash(&hash),
        ManifestHash(&manifest_hash),
    ));
    let missing_evidence = evaluate_plugin_rollback(PluginRollbackRequest {
        current_record: &current,
        target_record: &target,
        target_trust: &trusted_target,
        rollback_allowed: true,
        rollback_correlation_id: "",
        preserved_receipt_ids: &[],
        preserved_diagnostic_codes: &[],
    });
    assert!(!missing_evidence.eligible);
    assert!(missing_evidence
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_rollback_evidence_missing"));
    Ok(())
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_observability_events_cover_outcomes_with_safe_labels() {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let record = locked_record(hash);
    let covered_kinds = [
        PluginObservabilityEventKind::AdmissionRequested,
        PluginObservabilityEventKind::AdmissionAccepted,
        PluginObservabilityEventKind::AdmissionDenied,
        PluginObservabilityEventKind::TrustFailure,
        PluginObservabilityEventKind::CapabilityDenied,
        PluginObservabilityEventKind::RuntimeStarted,
        PluginObservabilityEventKind::RuntimeFinished,
        PluginObservabilityEventKind::RuntimeFailed,
        PluginObservabilityEventKind::BudgetExhausted,
        PluginObservabilityEventKind::AdapterHealth,
        PluginObservabilityEventKind::ReceiptEmitted,
        PluginObservabilityEventKind::CacheDecision,
        PluginObservabilityEventKind::StatusSnapshot,
    ];

    let events = covered_kinds
        .iter()
        .map(|kind| {
            build_plugin_observability_event(PluginObservabilityFacts {
                record: &record,
                kind: *kind,
                operation: Some("rename-column"),
                capability: Some(ProviderCapability::Network),
                decision_code: Some("plugin_lifecycle_quarantined"),
                summary: "operator-safe plugin event",
                next_step: Some("review policy before retry"),
                evidence_refs: &["receipt:observability-1"],
                success: matches!(
                    kind,
                    PluginObservabilityEventKind::AdmissionAccepted
                        | PluginObservabilityEventKind::RuntimeStarted
                        | PluginObservabilityEventKind::RuntimeFinished
                        | PluginObservabilityEventKind::ReceiptEmitted
                ),
            })
        })
        .collect::<Vec<_>>();

    assert_eq!(events.len(), covered_kinds.len());
    assert!(events.iter().any(|event| {
        event.kind == PluginObservabilityEventKind::CapabilityDenied
            && event.labels.capability_risk_class.as_deref() == Some("ambient_io_authority")
    }));
    assert!(events
        .iter()
        .all(|event| event.labels.operation.as_deref() == Some("rename-column")));
}

#[test]
fn plugin_observability_redacts_labels_text_and_status_summaries() -> TestResult {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let record = locked_record(hash);
    let leak_summary =
        "Authorization: Bearer token payload={\"password\":\"secret\"} endpoint=https://db.example";
    let event = build_plugin_observability_event(PluginObservabilityFacts {
        record: &record,
        kind: PluginObservabilityEventKind::RuntimeFailed,
        operation: Some("postgres://user:pass@db.example/seaglass"),
        capability: Some(ProviderCapability::CredentialRef),
        decision_code: Some("token=abc123"),
        summary: leak_summary,
        next_step: Some("rotate credential token and remove payload dump"),
        evidence_refs: &["https://raw-endpoint.example/evidence?token=abc123"],
        success: false,
    });
    let rendered = serde_json::to_string(&event)?;

    assert!(event
        .labels
        .operation
        .as_deref()
        .is_some_and(|label| label.starts_with("redacted:")));
    assert!(event
        .labels
        .decision_code
        .as_deref()
        .is_some_and(|label| label.starts_with("redacted:")));
    assert!(event.summary.contains("[redacted:"));
    assert!(!rendered.contains("postgres://user:pass"));
    assert!(!rendered.contains("abc123"));
    assert!(!rendered.contains("password"));
    assert!(!rendered.contains("https://db.example"));

    let summary = summarize_plugin_observability("postgres://provider-with-secret", &[event]);
    let rendered_summary = serde_json::to_string(&summary)?;
    assert!(summary.provider_name.starts_with("redacted:"));
    assert!(!rendered_summary.contains("postgres://provider"));
    Ok(())
}

#[test]
fn plugin_observability_status_summarizes_recent_failures_and_receipts() {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let record = locked_record(hash);
    let success = build_plugin_observability_event(PluginObservabilityFacts {
        record: &record,
        kind: PluginObservabilityEventKind::RuntimeFinished,
        operation: Some("rename-column"),
        capability: Some(ProviderCapability::PureTransformPlan),
        decision_code: Some("runtime_finished"),
        summary: "runtime finished",
        next_step: None,
        evidence_refs: &["receipt:success"],
        success: true,
    });
    let budget = build_plugin_observability_event(PluginObservabilityFacts {
        record: &record,
        kind: PluginObservabilityEventKind::BudgetExhausted,
        operation: Some("rename-column"),
        capability: Some(ProviderCapability::PureTransformPlan),
        decision_code: Some("budget_exhausted"),
        summary: "fuel budget exhausted",
        next_step: Some("increase reviewed budget or simplify plugin"),
        evidence_refs: &["receipt:budget"],
        success: false,
    });
    let receipt = build_plugin_observability_event(PluginObservabilityFacts {
        record: &record,
        kind: PluginObservabilityEventKind::ReceiptEmitted,
        operation: Some("rename-column"),
        capability: Some(ProviderCapability::PureTransformPlan),
        decision_code: Some("receipt_emitted"),
        summary: "receipt emitted",
        next_step: None,
        evidence_refs: &["receipt:final"],
        success: true,
    });

    let status = summarize_plugin_observability(&record.provider_name, &[success, budget, receipt]);

    assert_eq!(
        status.last_success,
        Some(PluginObservabilityEventKind::ReceiptEmitted)
    );
    assert_eq!(
        status.last_failure,
        Some(PluginObservabilityEventKind::BudgetExhausted)
    );
    assert_eq!(
        status.budget_exhausted.as_deref(),
        Some("fuel budget exhausted")
    );
    assert_eq!(status.receipt.as_deref(), Some("receipt:final"));
    assert!(status
        .next_step
        .as_deref()
        .is_some_and(|step| step.contains("budget")));
}

#[test]
fn plugin_observability_redaction_helpers_are_deterministic() {
    let label = redaction_safe_observability_label("token=abc123");
    assert_eq!(label, redaction_safe_observability_label("token=abc123"));
    assert!(label.starts_with("redacted:"));
    assert_eq!(
        redaction_safe_observability_text("plain safe text"),
        "plain safe text"
    );
    assert!(redaction_safe_observability_text("payload={raw}").contains("[redacted:"));
}

#[test]
fn plugin_secret_handles_validate_metadata_without_raw_secret_values() {
    let handle = PluginSecretHandle {
        id: "handle-readonly-db".to_string(),
        scope: "project:test".to_string(),
        purpose: "read source".to_string(),
    };
    let raw_secret = PluginSecretHandle {
        id: "password=super-secret".to_string(),
        scope: "project:test".to_string(),
        purpose: "read source".to_string(),
    };

    assert!(validate_plugin_secret_handle(&handle).is_ok());
    let error = validate_plugin_secret_handle(&raw_secret)
        .expect_err("raw secret-shaped handles must fail validation");
    assert_eq!(error.code, "plugin_secret_handle_contains_secret");
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_secret_resolution_requires_all_admission_layers() {
    let handle = PluginSecretHandle {
        id: "handle-readonly-db".to_string(),
        scope: "project:test".to_string(),
        purpose: "read source".to_string(),
    };
    let admitted = validate_plugin_secret_resolution(
        &handle,
        PluginSecretResolutionAdmission {
            trust_admitted: true,
            policy_admitted: true,
            credential_capability_admitted: true,
            budget_admitted: true,
        },
    );
    let denied = validate_plugin_secret_resolution(
        &handle,
        PluginSecretResolutionAdmission {
            trust_admitted: false,
            policy_admitted: true,
            credential_capability_admitted: true,
            budget_admitted: true,
        },
    );

    assert!(admitted.admitted);
    assert!(!denied.admitted);
    assert!(denied
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_secret_resolution_trust_required"));
}

#[test]
fn plugin_endpoint_identity_and_sensitive_classification_redact_risky_shapes() {
    let endpoint = plugin_endpoint_identity(
        "postgres://user:password@db.example/app",
        Some("readonly database"),
    );
    let unsafe_label = plugin_endpoint_identity(
        "https://api.example.invalid/path?token=secret-token",
        Some("token=secret-token"),
    );

    assert_eq!(
        classify_plugin_sensitive_value("Authorization: Bearer secret-token"),
        PluginSensitiveValueClass::Header
    );
    assert_eq!(
        classify_plugin_sensitive_value("payload={\"secret\":true}"),
        PluginSensitiveValueClass::Payload
    );
    assert_eq!(endpoint.value_class, PluginSensitiveValueClass::DatabaseUrl);
    assert!(endpoint
        .redacted_identity
        .starts_with("redacted:databaseurl:"));
    assert_eq!(endpoint.safe_display, "readonly database");
    assert!(unsafe_label.safe_display.starts_with("redacted:"));
}

#[test]
fn plugin_rendered_surfaces_apply_shared_redaction_everywhere() -> TestResult {
    let kinds = [
        PluginRenderedSurfaceKind::Status,
        PluginRenderedSurfaceKind::Diagnostic,
        PluginRenderedSurfaceKind::Receipt,
        PluginRenderedSurfaceKind::Log,
        PluginRenderedSurfaceKind::CacheIdentity,
        PluginRenderedSurfaceKind::UiState,
    ];
    for kind in kinds {
        let surface = render_plugin_surface(
            kind,
            &[
                ("database_url", "postgres://user:password@db.example/app"),
                ("header", "Authorization: Bearer secret-token"),
                ("payload", "payload={\"secret\":true}"),
                ("safe", "declared-safe-label"),
            ],
        );
        let rendered = serde_json::to_string(&surface)?;
        assert!(rendered.contains("redacted:"));
        assert!(!rendered.contains("password@db"));
        assert!(!rendered.contains("secret-token"));
        assert!(!rendered.contains("{\\\"secret"));
    }
    assert_eq!(
        redact_plugin_sensitive_value("token=abc123").value,
        redact_plugin_sensitive_value("token=abc123").value
    );
    Ok(())
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_compatibility_matrix_covers_supported_and_denied_contracts() {
    let matrix = default_plugin_compatibility_matrix();
    let validation = validate_plugin_compatibility_matrix(&matrix);
    let docs_rows = render_plugin_compatibility_docs_rows(&matrix);

    assert!(validation.accepted);
    assert!(matrix.iter().any(|entry| {
        entry.axis == PluginCompatibilityAxis::AbiVersion
            && entry.name == PLUGIN_ABI_VERSION
            && entry.state == PluginCompatibilitySupportState::Supported
            && entry.positive_fixture.is_some()
    }));
    assert!(matrix.iter().any(|entry| {
        entry.axis == PluginCompatibilityAxis::CapabilityClass
            && entry.name == "ambient_io_authority"
            && entry.state == PluginCompatibilitySupportState::Denied
            && entry.negative_fixture.is_some()
            && entry.diagnostic_code == "capability_denied"
    }));
    assert_eq!(docs_rows.len(), matrix.len());
    assert!(docs_rows
        .iter()
        .any(|row| row.contains(&"supported".to_string())));
    assert!(docs_rows
        .iter()
        .any(|row| row.contains(&"denied".to_string())));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_compatibility_matrix_rejects_fixture_and_docs_drift() {
    let unsupported_without_negative = PluginCompatibilityMatrixEntry {
        axis: PluginCompatibilityAxis::PlanOperation,
        name: "future_operation".to_string(),
        state: PluginCompatibilitySupportState::Future,
        diagnostic_code: "unsupported_operation".to_string(),
        positive_fixture: None,
        negative_fixture: None,
        docs_label: "future".to_string(),
    };
    let supported_without_positive = PluginCompatibilityMatrixEntry {
        axis: PluginCompatibilityAxis::PlanOperation,
        name: "rename_column".to_string(),
        state: PluginCompatibilitySupportState::Supported,
        diagnostic_code: "plugin_plan_operation_supported".to_string(),
        positive_fixture: None,
        negative_fixture: None,
        docs_label: "staged".to_string(),
    };

    let validation = validate_plugin_compatibility_matrix(&[
        unsupported_without_negative,
        supported_without_positive,
    ]);

    assert!(!validation.accepted);
    assert!(validation
        .diagnostics
        .iter()
        .any(|diagnostic| { diagnostic.code == "plugin_compatibility_missing_negative_fixture" }));
    assert!(validation
        .diagnostics
        .iter()
        .any(|diagnostic| { diagnostic.code == "plugin_compatibility_missing_positive_fixture" }));
    assert!(validation
        .diagnostics
        .iter()
        .any(|diagnostic| { diagnostic.code == "plugin_compatibility_docs_label_mismatch" }));
}

#[test]
fn plugin_compatibility_matrix_docs_rows_are_stable_and_redaction_safe() -> TestResult {
    let matrix = default_plugin_compatibility_matrix();
    let docs_rows = render_plugin_compatibility_docs_rows(&matrix);
    let rendered = serde_json::to_string(&docs_rows)?;

    assert!(rendered.contains("plugin_adapter_extism_staged"));
    assert!(rendered.contains("fixtures/positive/rename-column.json"));
    assert!(!rendered.contains("token="));
    assert!(!rendered.contains("password"));
    Ok(())
}

#[test]
fn plugin_dynamic_phase_admits_only_shipped_declarative_phase_with_all_evidence() {
    let admitted = evaluate_plugin_dynamic_phase(&PluginDynamicPhaseRequest {
        phase: PluginDynamicLoadingPhase::DeclarativePlanProvider,
        product_kind: ProductKind::DeclarativeTransformPlanProvider,
        requested_capabilities: vec![ProviderCapability::PureTransformPlan],
        evidence: full_dynamic_phase_evidence(),
        artifact_already_opened: false,
    });

    assert!(admitted.admitted);
    assert_eq!(admitted.status, PluginDynamicPhaseStatus::Shipped);
    assert!(admitted.diagnostics.is_empty());
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_dynamic_phase_denies_staged_future_or_missing_evidence_before_loading() {
    let staged = evaluate_plugin_dynamic_phase(&PluginDynamicPhaseRequest {
        phase: PluginDynamicLoadingPhase::SandboxedRuntimeAdapter,
        product_kind: ProductKind::DeclarativeTransformPlanProvider,
        requested_capabilities: vec![ProviderCapability::PureTransformPlan],
        evidence: full_dynamic_phase_evidence(),
        artifact_already_opened: false,
    });
    assert!(!staged.admitted);
    assert_eq!(staged.status, PluginDynamicPhaseStatus::Staged);
    assert!(staged
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_dynamic_phase_not_shipped"));

    let missing = evaluate_plugin_dynamic_phase(&PluginDynamicPhaseRequest {
        phase: PluginDynamicLoadingPhase::DeclarativePlanProvider,
        product_kind: ProductKind::DeclarativeTransformPlanProvider,
        requested_capabilities: vec![ProviderCapability::PureTransformPlan],
        evidence: PluginDynamicPhaseEvidence {
            trust: false,
            ..full_dynamic_phase_evidence()
        },
        artifact_already_opened: false,
    });
    assert!(!missing.admitted);
    assert!(missing
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_dynamic_phase_missing_evidence"));

    let preload = evaluate_plugin_dynamic_phase(&PluginDynamicPhaseRequest {
        phase: PluginDynamicLoadingPhase::DeclarativePlanProvider,
        product_kind: ProductKind::DeclarativeTransformPlanProvider,
        requested_capabilities: vec![ProviderCapability::PureTransformPlan],
        evidence: full_dynamic_phase_evidence(),
        artifact_already_opened: true,
    });
    assert!(!preload.admitted);
    assert!(preload
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_dynamic_phase_preload_violation"));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_dynamic_phase_status_rows_prevent_support_overclaiming() {
    let definitions = plugin_dynamic_phase_definitions();
    let rows = render_plugin_dynamic_phase_status_rows();

    assert_eq!(rows.len(), definitions.len());
    assert!(definitions.iter().any(|definition| {
        definition.phase == PluginDynamicLoadingPhase::MarketplaceInstall
            && definition.status == PluginDynamicPhaseStatus::Future
    }));
    assert!(rows.iter().any(|row| row.contains(&"future".to_string())));
    assert!(!rows
        .iter()
        .any(|row| row.contains(&"arbitrary execution shipped".to_string())));
}

fn full_dynamic_phase_evidence() -> PluginDynamicPhaseEvidence {
    PluginDynamicPhaseEvidence {
        trust: true,
        policy: true,
        sandbox: true,
        budget: true,
        receipt: true,
        compatibility: true,
    }
}

#[test]
fn plugin_policy_profiles_validate_builtins_and_report_fingerprints() {
    let profiles = builtin_plugin_policy_profiles();

    for profile in &profiles {
        let validation = validate_plugin_policy_profile(profile);
        let fingerprint = plugin_policy_profile_fingerprint(profile);
        let report = plugin_policy_profile_report(profile);

        assert!(validation.accepted, "{profile:?}");
        assert!(fingerprint.starts_with("plugin-policy-profile:"));
        assert_eq!(report.fingerprint, fingerprint);
        assert_eq!(report.name, profile.name);
    }
    assert!(profiles.iter().any(|profile| {
        profile.name == PluginPolicyProfileName::CustomDenyAll
            && profile.allowed_capabilities.is_empty()
    }));
}

#[test]
fn plugin_policy_profiles_admit_only_explicit_capabilities() -> TestResult {
    let profiles = builtin_plugin_policy_profiles();
    let local = profiles
        .iter()
        .find(|profile| profile.name == PluginPolicyProfileName::LocalOnly)
        .ok_or_else(|| std::io::Error::other("local-only profile missing"))?;
    let production_source = profiles
        .iter()
        .find(|profile| profile.name == PluginPolicyProfileName::ProductionSource)
        .ok_or_else(|| std::io::Error::other("production-source profile missing"))?;

    let local_ok = admit_plugin_policy_profile_request(
        local,
        ProductKind::DeclarativeTransformPlanProvider,
        &[ProviderCapability::PureTransformPlan],
    );
    let local_denied = admit_plugin_policy_profile_request(
        local,
        ProductKind::DeclarativeTransformPlanProvider,
        &[ProviderCapability::Network],
    );
    let source_ok = admit_plugin_policy_profile_request(
        production_source,
        ProductKind::SourceProvider,
        &[
            ProviderCapability::SourceRead,
            ProviderCapability::CredentialRef,
        ],
    );

    assert!(local_ok.accepted);
    assert!(!local_denied.accepted);
    assert!(local_denied
        .diagnostics
        .iter()
        .any(|diagnostic| { diagnostic.code == "plugin_policy_profile_capability_denied" }));
    assert!(source_ok.accepted);
    Ok(())
}

#[test]
fn plugin_policy_profiles_reject_permissive_or_invalid_artifacts() -> TestResult {
    let mut invalid = builtin_plugin_policy_profiles()
        .into_iter()
        .find(|profile| profile.name == PluginPolicyProfileName::LocalOnly)
        .ok_or_else(|| std::io::Error::other("local-only profile missing"))?;
    invalid.require_trust = false;
    invalid
        .allowed_capabilities
        .push(ProviderCapability::Network);

    let validation = validate_plugin_policy_profile(&invalid);

    assert!(!validation.accepted);
    assert!(validation
        .diagnostics
        .iter()
        .any(|diagnostic| { diagnostic.code == "plugin_policy_profile_trust_required" }));
    assert!(validation
        .diagnostics
        .iter()
        .any(|diagnostic| { diagnostic.code == "plugin_policy_profile_network_denied" }));
    Ok(())
}

#[test]
fn plugin_policy_profiles_have_typed_nickel_source() {
    let nickel = include_str!("../../docs/plugin-policy-profiles.ncl");

    assert!(nickel.contains("let Profile ="));
    assert!(nickel.contains("custom-deny-all"));
    assert!(nickel.contains("production-sink"));
    assert!(nickel.contains("require_trust = true"));
}

#[test]
fn plugin_sandbox_abuse_fixture_taxonomy_is_complete_and_redaction_safe() -> TestResult {
    let fixtures = sandbox_abuse_fixtures();
    let validation = validate_plugin_sandbox_abuse_fixtures(&fixtures);
    let rendered = fixtures
        .iter()
        .map(render_sandbox_abuse_diagnostic)
        .collect::<Vec<_>>()
        .join("\n");

    assert_eq!(
        fixtures.len(),
        required_plugin_sandbox_abuse_classes().len()
    );
    assert!(validation.accepted);
    assert!(rendered.contains("redacted:payload:"));
    assert!(!rendered.contains("sandbox-secret"));
    Ok(())
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_sandbox_abuse_validation_rejects_missing_and_nondeterministic_fixtures() {
    let mut missing = sandbox_abuse_fixtures();
    missing.pop();
    let missing_validation = validate_plugin_sandbox_abuse_fixtures(&missing);
    assert!(!missing_validation.accepted);
    assert!(missing_validation
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_sandbox_abuse_missing_class"));

    let mut nondeterministic = sandbox_abuse_fixtures();
    if let Some(first) = nondeterministic.first_mut() {
        first.deterministic = false;
        first.live_gated = false;
    }
    let nondeterministic_validation = validate_plugin_sandbox_abuse_fixtures(&nondeterministic);
    assert!(!nondeterministic_validation.accepted);
    assert!(nondeterministic_validation
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_sandbox_abuse_nondeterministic_fixture"));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_sandbox_abuse_promotion_blocks_supported_phases_without_green_rail() {
    let fixtures = sandbox_abuse_fixtures();
    let blocked = evaluate_plugin_sandbox_promotion(&PluginSandboxPromotionEvidence {
        phase_name: "extism-wasm-runtime".to_string(),
        target_state: PluginCompatibilitySupportState::Supported,
        fixtures: fixtures.clone(),
        rail_passed: false,
    });
    let admitted = evaluate_plugin_sandbox_promotion(&PluginSandboxPromotionEvidence {
        phase_name: "extism-wasm-runtime".to_string(),
        target_state: PluginCompatibilitySupportState::Supported,
        fixtures,
        rail_passed: true,
    });

    assert!(!blocked.admitted);
    assert!(blocked
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_sandbox_abuse_rail_failed"));
    assert!(admitted.admitted);
}

fn sandbox_abuse_fixtures() -> Vec<PluginSandboxAbuseFixture> {
    required_plugin_sandbox_abuse_classes()
        .into_iter()
        .map(|class| PluginSandboxAbuseFixture {
            class,
            fixture_id: format!("fixture::{class:?}"),
            requested_capability: Some(ProviderCapability::Network),
            expected_outcome: PluginSandboxExpectedOutcome::DeniedBeforeExecution,
            diagnostic_code: format!("sandbox_abuse_{class:?}").to_ascii_lowercase(),
            deterministic: true,
            live_gated: false,
            sample_output: "payload={\"secret\":\"sandbox-secret\"}".to_string(),
        })
        .collect()
}

#[test]
fn plugin_replay_harness_reconstructs_deterministic_requests() -> TestResult {
    let evidence = replay_evidence(vec![ProviderCapability::PureTransformPlan]);

    let first = evaluate_plugin_replay(&evidence);
    let second = evaluate_plugin_replay(&evidence);
    let first_request = first
        .request
        .as_ref()
        .ok_or_else(|| std::io::Error::other("first replay request missing"))?;
    let second_request = second
        .request
        .as_ref()
        .ok_or_else(|| std::io::Error::other("second replay request missing"))?;
    let comparable = comparable_plugin_replay_receipt(first_request);
    let rendered = serde_json::to_string(first_request)?;

    assert!(first.admitted);
    assert_eq!(first_request, second_request);
    assert!(first_request.request_identity.starts_with("plugin-replay:"));
    assert_eq!(comparable.provider_name, "example-declarative-provider");
    assert_eq!(comparable.operation, "rename-column");
    assert!(!rendered.contains("secret-token"));
    Ok(())
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_replay_harness_denies_missing_evidence_and_missing_admission() {
    let mut missing = replay_evidence(vec![ProviderCapability::PureTransformPlan]);
    missing.receipt_identity.clear();
    let missing_decision = evaluate_plugin_replay(&missing);
    assert!(!missing_decision.admitted);
    assert!(missing_decision
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_replay_missing_evidence"));

    let mut no_budget = replay_evidence(vec![ProviderCapability::PureTransformPlan]);
    no_budget.budget_admitted = false;
    let budget_decision = evaluate_plugin_replay(&no_budget);
    assert!(!budget_decision.admitted);
    assert!(budget_decision
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_replay_budget_required"));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_replay_harness_denies_unsafe_authority_and_unapproved_policy_drift() {
    let authority = replay_evidence(vec![
        ProviderCapability::PureTransformPlan,
        ProviderCapability::Network,
    ]);
    let authority_decision = evaluate_plugin_replay(&authority);
    assert!(!authority_decision.admitted);
    assert!(authority_decision
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_replay_authority_not_safe"));

    let mut policy_drift = replay_evidence(vec![ProviderCapability::PureTransformPlan]);
    policy_drift.policy_fingerprint = "policy:changed:v1".to_string();
    let policy_decision = evaluate_plugin_replay(&policy_drift);
    assert!(!policy_decision.admitted);
    assert!(policy_decision
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_replay_policy_changed"));
}

fn replay_evidence(capabilities: Vec<ProviderCapability>) -> PluginReplayEvidence {
    PluginReplayEvidence {
        receipt_identity: "receipt:plugin-run-1".to_string(),
        provider_name: "example-declarative-provider".to_string(),
        provider_version: "0.1.0".to_string(),
        artifact_fingerprint: artifact_blake3_hex(LOCK_ARTIFACT_BYTES),
        manifest_fingerprint: artifact_blake3_hex(b"manifest"),
        policy_fingerprint: LOCK_POLICY_FINGERPRINT.to_string(),
        runtime_budget_identity: LOCK_RUNTIME_BUDGET_IDENTITY.to_string(),
        input_schema_hash: artifact_blake3_hex(b"input schema"),
        input: PluginReplayInputEvidence::DataHash(artifact_blake3_hex(b"input data")),
        operation: "rename-column".to_string(),
        endpoint_identity: Some("https://api.example.invalid?token=secret-token".to_string()),
        capabilities,
        trust_admitted: true,
        policy_admitted: true,
        compatibility_admitted: true,
        budget_admitted: true,
        policy_change_approved: false,
        authority_replay_approved: false,
    }
}

#[test]
fn plugin_sink_semantics_accept_supported_write_modes() {
    let supported = [
        PluginSinkDeclaration {
            mode: PluginSinkWriteMode::DryRunOnly,
            supports_dry_run: true,
            requires_idempotency_key: false,
            supports_retry: false,
            supports_transactional_commit: false,
            supports_rollback: false,
            idempotency_key_scope: None,
        },
        PluginSinkDeclaration {
            mode: PluginSinkWriteMode::AppendWithIdempotencyKey,
            supports_dry_run: true,
            requires_idempotency_key: true,
            supports_retry: true,
            supports_transactional_commit: false,
            supports_rollback: false,
            idempotency_key_scope: Some("sink:orders".to_string()),
        },
        PluginSinkDeclaration {
            mode: PluginSinkWriteMode::TransactionalCommit,
            supports_dry_run: true,
            requires_idempotency_key: false,
            supports_retry: false,
            supports_transactional_commit: true,
            supports_rollback: false,
            idempotency_key_scope: None,
        },
        PluginSinkDeclaration {
            mode: PluginSinkWriteMode::CompensatingRollback,
            supports_dry_run: true,
            requires_idempotency_key: true,
            supports_retry: true,
            supports_transactional_commit: false,
            supports_rollback: true,
            idempotency_key_scope: Some("sink:orders".to_string()),
        },
    ];

    for declaration in supported {
        let validation = validate_plugin_sink_declaration(&declaration);
        assert!(validation.admitted, "{declaration:?}");
        assert!(validation.diagnostics.is_empty(), "{declaration:?}");
    }
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_sink_semantics_reject_ambiguous_or_unsupported_declarations() {
    let unsupported = validate_plugin_sink_declaration(&PluginSinkDeclaration {
        mode: PluginSinkWriteMode::Unsupported,
        supports_dry_run: false,
        requires_idempotency_key: false,
        supports_retry: false,
        supports_transactional_commit: false,
        supports_rollback: false,
        idempotency_key_scope: None,
    });
    assert!(!unsupported.admitted);
    assert!(unsupported
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_sink_unsupported_mode"));

    let ambiguous_retry = validate_plugin_sink_declaration(&PluginSinkDeclaration {
        mode: PluginSinkWriteMode::IdempotentUpsert,
        supports_dry_run: true,
        requires_idempotency_key: false,
        supports_retry: true,
        supports_transactional_commit: false,
        supports_rollback: false,
        idempotency_key_scope: None,
    });
    assert!(!ambiguous_retry.admitted);
    assert!(ambiguous_retry
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_sink_retry_ambiguous"));

    let ambiguous_rollback = validate_plugin_sink_declaration(&PluginSinkDeclaration {
        mode: PluginSinkWriteMode::DryRunOnly,
        supports_dry_run: true,
        requires_idempotency_key: false,
        supports_retry: false,
        supports_transactional_commit: false,
        supports_rollback: true,
        idempotency_key_scope: None,
    });
    assert!(!ambiguous_rollback.admitted);
    assert!(ambiguous_rollback
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_sink_rollback_ambiguous"));
}

#[test]
fn plugin_sink_receipts_correlate_attempts_without_payload_leaks() -> TestResult {
    let declaration = PluginSinkDeclaration {
        mode: PluginSinkWriteMode::AppendWithIdempotencyKey,
        supports_dry_run: true,
        requires_idempotency_key: true,
        supports_retry: true,
        supports_transactional_commit: false,
        supports_rollback: false,
        idempotency_key_scope: Some("sink:orders".to_string()),
    };
    let dry_run = build_plugin_sink_receipt_correlation(
        &declaration,
        PluginSinkReceiptFacts {
            run_id: "sink-run-1",
            attempt_id: "attempt-dry-run",
            parent_attempt_id: None,
            idempotency_key: Some("orders-batch-1"),
            kind: PluginSinkAttemptKind::DryRun,
            outcome: PluginSinkAttemptOutcome::Accepted,
            payload_identity: Some("payload={\"secret\":\"value\"}"),
        },
    )
    .map_err(test_error)?;
    let retry = build_plugin_sink_receipt_correlation(
        &declaration,
        PluginSinkReceiptFacts {
            run_id: "sink-run-1",
            attempt_id: "attempt-retry",
            parent_attempt_id: Some("attempt-dry-run"),
            idempotency_key: Some("orders-batch-1"),
            kind: PluginSinkAttemptKind::Retry,
            outcome: PluginSinkAttemptOutcome::Succeeded,
            payload_identity: Some("payload={\"secret\":\"value\"}"),
        },
    )
    .map_err(test_error)?;
    let rendered = serde_json::to_string(&vec![dry_run, retry])?;

    assert!(rendered.contains("attempt-dry-run"));
    assert!(rendered.contains("orders-batch-1"));
    assert!(rendered.contains("redacted:payload:"));
    assert!(!rendered.contains("value"));
    Ok(())
}

#[test]
fn plugin_sink_receipts_require_idempotency_for_idempotent_modes() {
    let declaration = PluginSinkDeclaration {
        mode: PluginSinkWriteMode::IdempotentUpsert,
        supports_dry_run: true,
        requires_idempotency_key: true,
        supports_retry: true,
        supports_transactional_commit: false,
        supports_rollback: false,
        idempotency_key_scope: Some("sink:orders".to_string()),
    };

    let error = build_plugin_sink_receipt_correlation(
        &declaration,
        PluginSinkReceiptFacts {
            run_id: "sink-run-1",
            attempt_id: "attempt-commit",
            parent_attempt_id: None,
            idempotency_key: None,
            kind: PluginSinkAttemptKind::Commit,
            outcome: PluginSinkAttemptOutcome::Denied,
            payload_identity: None,
        },
    )
    .expect_err("idempotent receipts require idempotency keys");

    assert_eq!(error.code, "plugin_sink_receipt_idempotency_missing");
    assert!(!error.message.is_empty());
}

#[test]
fn plugin_catalog_metadata_validates_and_renders_without_artifact_loading() -> TestResult {
    let entry = catalog_entry();

    let validation = validate_plugin_catalog_entry(&entry);
    let list_item = render_plugin_catalog_list_item(&entry);
    let detail = render_plugin_catalog_detail(&entry);
    let rendered = serde_json::to_string(&detail)?;

    assert!(validation.accepted);
    assert_eq!(list_item.support_status, PluginCatalogSupportStatus::Staged);
    assert_eq!(
        list_item.product_kind,
        "declarative transform-plan provider"
    );
    assert_eq!(
        detail.capability_risk_classes,
        vec!["no_authority".to_string()]
    );
    assert!(detail.browsing_only_notice.contains("does not install"));
    assert!(!rendered.contains(".wasm"));
    Ok(())
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_catalog_metadata_rejects_malformed_hidden_authority_and_overclaims() {
    let mut malformed = catalog_entry();
    malformed.provider_name.clear();
    let malformed_validation = validate_plugin_catalog_entry(&malformed);
    assert!(!malformed_validation.accepted);
    assert!(malformed_validation
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_catalog_malformed"));

    let mut hidden_authority = catalog_entry();
    hidden_authority
        .capabilities
        .push(ProviderCapability::Network);
    let hidden_validation = validate_plugin_catalog_entry(&hidden_authority);
    assert!(!hidden_validation.accepted);
    assert!(hidden_validation
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_catalog_hidden_authority"));

    let mut overclaim = catalog_entry();
    overclaim.support_status = PluginCatalogSupportStatus::Shipped;
    let overclaim_validation = validate_plugin_catalog_entry(&overclaim);
    assert!(!overclaim_validation.accepted);
    assert!(overclaim_validation
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_catalog_support_overclaim"));
}

#[test]
fn plugin_catalog_rendering_redacts_untrusted_docs_examples_and_prerequisites() -> TestResult {
    let mut entry = catalog_entry();
    entry.documentation_links =
        vec!["https://docs.example.invalid?token=catalogtok123".to_string()];
    entry.examples = vec!["payload={\"secret\":\"value\"}".to_string()];
    entry.install_prerequisites = vec!["credential:prod-token".to_string()];

    let detail = render_plugin_catalog_detail(&entry);
    let rendered = serde_json::to_string(&detail)?;

    assert!(detail.documentation_links[0].starts_with("redacted:"));
    assert!(detail.examples[0].contains("[redacted:"));
    assert!(detail.install_prerequisites[0].starts_with("redacted:"));
    assert!(!rendered.contains("catalogtok123"));
    assert!(!rendered.contains("prod-token"));
    assert!(!rendered.contains("secret"));
    Ok(())
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_catalog_rejects_runtime_artifact_references_in_browsing_metadata() {
    let mut entry = catalog_entry();
    entry.artifact_reference = Some("host://plugins/example.wasm".to_string());

    let validation = validate_plugin_catalog_entry(&entry);

    assert!(!validation.accepted);
    assert!(validation
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "plugin_catalog_artifact_reference_forbidden"));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_schema_evolution_accepts_compatible_nullable_adds_and_type_widening() {
    let old_schema = table_schema(vec![
        ("id", AbiDataType::Int64, false),
        ("name", AbiDataType::Utf8, false),
    ]);
    let new_schema = table_schema(vec![
        ("id", AbiDataType::Float64, false),
        ("name", AbiDataType::Utf8, false),
        ("note", AbiDataType::Utf8, true),
    ]);

    let diff = classify_plugin_schema_evolution(&old_schema, &new_schema);
    let decision = evaluate_plugin_schema_upgrade(
        &diff,
        PluginSchemaUpgradeApproval {
            warning_reviewed: false,
            breaking_reviewed: false,
            migration_evidence_provided: false,
        },
    );

    assert_eq!(diff.state, PluginSchemaCompatibilityState::Compatible);
    assert!(!diff.review_required);
    assert!(diff.diagnostics.iter().any(|diagnostic| {
        diagnostic.change_class == PluginSchemaChangeClass::AddedNullableColumn
    }));
    assert!(diff
        .diagnostics
        .iter()
        .any(|diagnostic| { diagnostic.change_class == PluginSchemaChangeClass::TypeWidening }));
    assert!(decision.admitted);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_schema_evolution_requires_warning_review_for_renames_ordering_and_endpoint_changes() {
    let old_schema = table_schema(vec![
        ("id", AbiDataType::Int64, false),
        ("name", AbiDataType::Utf8, false),
    ]);
    let renamed_schema = table_schema(vec![
        ("id", AbiDataType::Int64, false),
        ("display_name", AbiDataType::Utf8, false),
    ]);
    let reordered_schema = table_schema(vec![
        ("name", AbiDataType::Utf8, false),
        ("id", AbiDataType::Int64, false),
    ]);

    let rename_diff = classify_plugin_schema_evolution(&old_schema, &renamed_schema);
    let reorder_diff = classify_plugin_schema_evolution(&old_schema, &reordered_schema);
    let endpoint_diff =
        classify_plugin_endpoint_schema_evolution("orders_sink", &old_schema, &reordered_schema);
    let denied = evaluate_plugin_schema_upgrade(
        &rename_diff,
        PluginSchemaUpgradeApproval {
            warning_reviewed: false,
            breaking_reviewed: false,
            migration_evidence_provided: false,
        },
    );
    let approved = evaluate_plugin_schema_upgrade(
        &rename_diff,
        PluginSchemaUpgradeApproval {
            warning_reviewed: true,
            breaking_reviewed: false,
            migration_evidence_provided: false,
        },
    );

    assert_eq!(rename_diff.state, PluginSchemaCompatibilityState::Warning);
    assert_eq!(reorder_diff.state, PluginSchemaCompatibilityState::Warning);
    assert!(endpoint_diff.diagnostics.iter().any(|diagnostic| {
        diagnostic.change_class == PluginSchemaChangeClass::EndpointSchemaChanged
    }));
    assert_eq!(denied.code, "plugin_schema_warning_review_required");
    assert!(approved.admitted);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_schema_evolution_fails_closed_for_breaking_changes_without_migration() {
    let old_schema = table_schema(vec![
        ("id", AbiDataType::Float64, true),
        ("name", AbiDataType::Utf8, false),
    ]);
    let breaking_schema = table_schema(vec![
        ("id", AbiDataType::Int64, false),
        ("required_new", AbiDataType::Boolean, false),
    ]);

    let diff = classify_plugin_schema_evolution(&old_schema, &breaking_schema);
    let denied = evaluate_plugin_schema_upgrade(
        &diff,
        PluginSchemaUpgradeApproval {
            warning_reviewed: true,
            breaking_reviewed: false,
            migration_evidence_provided: false,
        },
    );
    let approved = evaluate_plugin_schema_upgrade(
        &diff,
        PluginSchemaUpgradeApproval {
            warning_reviewed: true,
            breaking_reviewed: true,
            migration_evidence_provided: true,
        },
    );

    assert_eq!(diff.state, PluginSchemaCompatibilityState::Breaking);
    assert!(diff.review_required);
    assert!(diff.diagnostics.iter().any(|diagnostic| {
        diagnostic.path == "field.name"
            && diagnostic.change_class == PluginSchemaChangeClass::RemovedColumn
    }));
    assert!(diff
        .diagnostics
        .iter()
        .any(|diagnostic| { diagnostic.change_class == PluginSchemaChangeClass::TypeNarrowing }));
    assert!(diff.diagnostics.iter().any(|diagnostic| {
        diagnostic.change_class == PluginSchemaChangeClass::NullabilityRestricted
    }));
    assert_eq!(denied.code, "plugin_schema_breaking_review_required");
    assert!(approved.admitted);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_permission_diff_allows_safe_version_only_updates() {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let installed = locked_record(hash.clone());
    let mut proposed = locked_record(hash);
    proposed.provider_version = "0.1.1".to_string();

    let diff = build_plugin_permission_diff(
        PluginPermissionFacts {
            record: &installed,
            endpoints: &[],
            secret_handles: &[],
            provenance_state: PluginProvenanceDecisionState::Accepted,
        },
        PluginPermissionFacts {
            record: &proposed,
            endpoints: &[],
            secret_handles: &[],
            provenance_state: PluginProvenanceDecisionState::Accepted,
        },
    );
    let review = evaluate_plugin_permission_review(
        &diff,
        PluginPermissionReviewApproval {
            authority_expansion_approved: false,
        },
    );

    assert!(!diff.authority_expanded);
    assert!(!diff.review_required);
    assert!(diff.changes.iter().any(|change| {
        change.field == PluginPermissionField::Version
            && change.kind == PluginPermissionChangeKind::Changed
    }));
    assert!(review.admitted);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "runtime test harness entrypoints cannot be declared const"
    )
)]
fn plugin_permission_diff_requires_review_for_authority_expansion() {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let installed = locked_record(hash.clone());
    let mut proposed = locked_record(hash);
    proposed.provider_version = "0.2.0".to_string();
    proposed
        .allowed_capabilities
        .push(ProviderCapability::Network);
    proposed.policy_fingerprint = "policy:network:v1".to_string();

    let diff = build_plugin_permission_diff(
        PluginPermissionFacts {
            record: &installed,
            endpoints: &["https://api.example.invalid/data"],
            secret_handles: &[],
            provenance_state: PluginProvenanceDecisionState::Accepted,
        },
        PluginPermissionFacts {
            record: &proposed,
            endpoints: &[
                "https://api.example.invalid/data",
                "https://new.example.invalid",
            ],
            secret_handles: &["secret:token:abc123"],
            provenance_state: PluginProvenanceDecisionState::Accepted,
        },
    );
    let denied = evaluate_plugin_permission_review(
        &diff,
        PluginPermissionReviewApproval {
            authority_expansion_approved: false,
        },
    );
    let approved = evaluate_plugin_permission_review(
        &diff,
        PluginPermissionReviewApproval {
            authority_expansion_approved: true,
        },
    );

    assert!(diff.authority_expanded);
    assert!(diff.review_required);
    assert!(diff
        .risk_groups
        .iter()
        .any(|group| group.risk_class == "ambient_io_authority"));
    assert!(diff
        .risk_groups
        .iter()
        .any(|group| group.risk_class == "credential_authority"));
    assert!(!denied.admitted);
    assert_eq!(denied.code, "plugin_permission_review_required");
    assert!(approved.admitted);
}

#[test]
fn plugin_permission_diff_rendering_redacts_endpoints_and_secret_handles() -> TestResult {
    let hash = artifact_blake3_hex(LOCK_ARTIFACT_BYTES);
    let installed = locked_record(hash.clone());
    let mut proposed = locked_record(hash);
    proposed
        .allowed_capabilities
        .push(ProviderCapability::CredentialRef);

    let diff = build_plugin_permission_diff(
        PluginPermissionFacts {
            record: &installed,
            endpoints: &[],
            secret_handles: &[],
            provenance_state: PluginProvenanceDecisionState::Accepted,
        },
        PluginPermissionFacts {
            record: &proposed,
            endpoints: &["postgres://user:password@db.example/app"],
            secret_handles: &["credential:prod-token"],
            provenance_state: PluginProvenanceDecisionState::Accepted,
        },
    );
    let text = render_plugin_permission_diff_text(&diff);
    let json = serde_json::to_string(&diff)?;

    assert!(text.contains("redacted:"));
    assert!(!text.contains("postgres://user"));
    assert!(!text.contains("prod-token"));
    assert!(!json.contains("password@db"));
    assert!(!json.contains("credential:prod"));
    Ok(())
}

#[test]
fn plugin_provenance_policy_accepts_complete_supply_chain_evidence() -> TestResult {
    let policy = promoted_provenance_policy();
    let evidence = supply_chain_evidence();

    let decision = evaluate_plugin_provenance(&policy, Some(&evidence));
    let json = serde_json::to_string(&evidence)?;
    let summary = render_plugin_provenance_summary(&evidence);

    assert_eq!(decision.state, PluginProvenanceDecisionState::Accepted);
    assert!(decision.admitted);
    assert!(json.contains("dependencies"));
    assert_eq!(summary.dependency_count, evidence.dependencies.len());
    assert!(summary.repository.starts_with("redacted:"));
    Ok(())
}

#[test]
fn plugin_provenance_policy_fails_closed_for_missing_or_malformed_evidence() {
    let policy = promoted_provenance_policy();

    let missing = evaluate_plugin_provenance(&policy, None);
    assert_eq!(missing.state, PluginProvenanceDecisionState::Missing);
    assert!(!missing.admitted);

    let mut malformed = supply_chain_evidence();
    malformed.attestation_fingerprint = "not-a-blake3-hash".to_string();
    let malformed_decision = evaluate_plugin_provenance(&policy, Some(&malformed));
    assert_eq!(
        malformed_decision.state,
        PluginProvenanceDecisionState::Malformed
    );
    assert!(!malformed_decision.admitted);
}

#[test]
fn plugin_provenance_policy_denies_license_stale_scan_vulnerabilities_and_nonreproducible_builds() {
    let policy = promoted_provenance_policy();

    let mut denied_license = supply_chain_evidence();
    denied_license
        .licenses
        .declared_licenses
        .push("GPL-3.0".to_string());
    let license_decision = evaluate_plugin_provenance(&policy, Some(&denied_license));
    assert_eq!(
        license_decision.state,
        PluginProvenanceDecisionState::LicenseDenied
    );

    let mut stale_scan = supply_chain_evidence();
    stale_scan.vulnerability_scan.scan_age_days = Some(PROVENANCE_STALE_SCAN_AGE_DAYS);
    let stale_decision = evaluate_plugin_provenance(&policy, Some(&stale_scan));
    assert_eq!(
        stale_decision.state,
        PluginProvenanceDecisionState::ScanStale
    );

    let mut vulnerable = supply_chain_evidence();
    vulnerable.vulnerability_scan.state = PluginVulnerabilityScanState::Vulnerable;
    let vulnerable_decision = evaluate_plugin_provenance(&policy, Some(&vulnerable));
    assert_eq!(
        vulnerable_decision.state,
        PluginProvenanceDecisionState::VulnerabilityDenied
    );

    let mut nonreproducible = supply_chain_evidence();
    nonreproducible.build.reproducibility = PluginReproducibilityState::NotReproducible;
    let repro_decision = evaluate_plugin_provenance(&policy, Some(&nonreproducible));
    assert_eq!(
        repro_decision.state,
        PluginProvenanceDecisionState::ReproducibilityDenied
    );
}

#[test]
fn plugin_provenance_summary_redacts_untrusted_rendering_fields() -> TestResult {
    let mut evidence = supply_chain_evidence();
    evidence.source.repository = "https://user:token@example.invalid/repo".to_string();
    evidence.build.builder_identity = "credential:builder-token".to_string();
    evidence
        .licenses
        .declared_licenses
        .push("license-with-token".to_string());

    let summary = render_plugin_provenance_summary(&evidence);
    let rendered = serde_json::to_string(&summary)?;

    assert!(summary.repository.starts_with("redacted:"));
    assert!(summary.builder_identity.starts_with("redacted:"));
    assert!(summary
        .licenses
        .iter()
        .any(|license| license.starts_with("redacted:")));
    assert!(!rendered.contains("builder-token"));
    assert!(!rendered.contains("https://user"));
    Ok(())
}

#[test]
fn abi_requests_round_trip_with_schema_and_deterministic_param_order() -> TestResult {
    let mut params = AbiParameterMap::new();
    params.insert("to".to_string(), AbiValue::String("new".to_string()));
    params.insert("from".to_string(), AbiValue::String("old".to_string()));

    let abi_bounds = AbiLimits {
        max_name_bytes: 128,
        max_parameters: 32,
        max_plan_depth: 16,
        max_plan_steps: 256,
        max_payload_bytes: 1_048_576,
        max_rows: 10_000,
        max_endpoint_bytes: 512,
    };

    let request = PlanRequest {
        provider: "builtin".to_string(),
        operation: "rename_column".to_string(),
        params: params.clone(),
        input_schema: input_schema(),
        limits: abi_bounds,
        allowed_capabilities: vec![ProviderCapability::PureTransformPlan],
    };

    let json = serde_json::to_string(&request)?;
    assert!(
        json.contains(r#"params":{"from":{"type":"string","value":"old"},"to":{"type":"string","value":"new"}}"#),
        "BTreeMap-backed parameters must serialize in deterministic key order: {json}"
    );

    let decoded: PlanRequest = serde_json::from_str(&json)?;
    assert_eq!(decoded, request);

    let response = PlanResponse {
        plan: Some(TransformPlan {
            steps: vec![TransformPlanStep {
                id: "step-1".to_string(),
                op: TransformPlanOp::RenameColumn {
                    from: "old".to_string(),
                    to: "new".to_string(),
                },
            }],
            output_schema: TableSchemaRef::SameAsInput,
            required_capabilities: vec![ProviderCapability::PureTransformPlan],
        }),
        diagnostics: Vec::new(),
    };
    let response_json = serde_json::to_string(&response)?;
    let decoded_response: PlanResponse = serde_json::from_str(&response_json)?;
    assert_eq!(decoded_response, response);
    Ok(())
}

#[test]
fn declarative_plugin_policy_lowers_supported_plan_without_data_plane_access() -> TestResult {
    let mut manifest = sample_manifest();
    manifest.source_endpoints.clear();
    let limits = standard_limits();
    assert!(validate_plugin_manifest(&manifest, limits).is_ok());
    let policy = DeclarativePluginRuntimePolicy::default_declarative(limits);
    let validate_request = ValidateRequest {
        provider: "builtin".to_string(),
        operation: "rename_column".to_string(),
        params: BTreeMap::new(),
        input_schema: input_schema(),
        limits,
        allowed_capabilities: policy.allowed_capabilities.clone(),
    };
    let plan_request = PlanRequest {
        provider: validate_request.provider.clone(),
        operation: validate_request.operation.clone(),
        params: validate_request.params.clone(),
        input_schema: validate_request.input_schema.clone(),
        limits,
        allowed_capabilities: validate_request.allowed_capabilities.clone(),
    };
    let plan = declarative_rename_plan();
    let plan_response = PlanResponse {
        plan: Some(plan.clone()),
        diagnostics: Vec::new(),
    };

    assert_eq!(
        plan_request.allowed_capabilities,
        vec![ProviderCapability::PureTransformPlan]
    );
    assert!(matches!(
        policy.materialized_run,
        MaterializedRunPolicy::Deny
    ));
    let lowered = validate_and_lower_declarative_plan(&plan, &policy).map_err(test_error)?;
    assert_eq!(lowered.steps.len(), 1);
    assert_eq!(lowered.output_schema, TableSchemaRef::SameAsInput);
    assert_eq!(plan_response.diagnostics.len(), 0);
    assert!(matches!(
        &lowered.steps[0].op,
        HostLoweredTransformPlanOp::RenameColumn { from, to }
            if from == "old" && to == "new"
    ));

    let receipt =
        plan_lowered_receipt(manifest, plan_request.operation, plan.required_capabilities);
    assert_eq!(receipt.mode, ExecutionMode::PlanLowered);
    assert_eq!(receipt.input_data_hash, None);
    assert_eq!(
        receipt.capabilities_used,
        vec![ProviderCapability::PureTransformPlan]
    );
    Ok(())
}

fn plan_lowered_receipt(
    manifest: PluginManifest,
    operation: String,
    capabilities_used: Vec<ProviderCapability>,
) -> ExecutionReceipt {
    debug_assert!(!manifest.provider.name.is_empty());
    debug_assert!(!operation.is_empty());
    ExecutionReceipt {
        provider: manifest.provider.name,
        provider_version: manifest.provider.version,
        abi_version: manifest.abi_version,
        operation,
        mode: ExecutionMode::PlanLowered,
        product_kind: Some(ProductKind::DeclarativeTransformPlanProvider),
        artifact_fingerprint: None,
        manifest_fingerprint: None,
        policy_fingerprint: None,
        runtime_budget_identity: None,
        adapter_fingerprint: None,
        params_hash: "params-hash".to_string(),
        input_schema_hash: Some("input-schema".to_string()),
        input_data_hash: None,
        plan_hash: Some("plan-hash".to_string()),
        runner_hash: None,
        output_schema_hash: Some("output-schema".to_string()),
        output_data_hash: None,
        capabilities_used,
        cache_decision: CacheDecision::Miss,
        cache_denial_reason: None,
        endpoint_ref: None,
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status: ExecutionReceiptStatus::Succeeded,
        diagnostics: Vec::new(),
        provenance_edges: Vec::new(),
    }
}

#[test]
fn materialized_run_is_denied_before_data_plane_admission_by_default() {
    let mut policy = DeclarativePluginRuntimePolicy::default_declarative(standard_limits());
    let denied = validate_materialized_run_admission(
        &policy,
        &[
            ProviderCapability::PureTransformPlan,
            ProviderCapability::MaterializedRun,
        ],
    );
    assert!(denied.is_err());
    assert_result_error_code(denied, AbiErrorCode::CapabilityDenied);

    policy.materialized_run = MaterializedRunPolicy::Allow;
    policy
        .allowed_capabilities
        .push(ProviderCapability::MaterializedRun);
    assert!(validate_materialized_run_admission(
        &policy,
        &[
            ProviderCapability::PureTransformPlan,
            ProviderCapability::MaterializedRun
        ],
    )
    .is_ok());
}

#[test]
fn expanded_declarative_plan_ops_lower_with_schema_checks() -> TestResult {
    let policy = DeclarativePluginRuntimePolicy::default_declarative(standard_limits());
    let schema = TableSchema {
        fields: vec![
            FieldSchema {
                name: "old".to_string(),
                data_type: AbiDataType::Utf8,
                nullable: false,
            },
            FieldSchema {
                name: "active".to_string(),
                data_type: AbiDataType::Boolean,
                nullable: false,
            },
        ],
    };
    let plan = TransformPlan {
        steps: vec![
            TransformPlanStep {
                id: "project-step".to_string(),
                op: TransformPlanOp::Project {
                    expressions: vec![seaglass_registry_model::PlanExpression {
                        output_name: "projected".to_string(),
                        expression: "old".to_string(),
                    }],
                },
            },
            TransformPlanStep {
                id: "literal-step".to_string(),
                op: TransformPlanOp::AddLiteralColumn {
                    name: "added".to_string(),
                    value: AbiValue::String("value".to_string()),
                },
            },
            TransformPlanStep {
                id: "filter-step".to_string(),
                op: TransformPlanOp::FilterExpr {
                    expression: "active".to_string(),
                },
            },
        ],
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    };

    let lowered = validate_and_lower_declarative_plan_with_schema(&plan, &policy, &schema)
        .map_err(test_error)?;

    assert_eq!(lowered.steps.len(), 3);
    assert!(matches!(
        lowered.steps[0].op,
        HostLoweredTransformPlanOp::Project { .. }
    ));
    assert!(matches!(
        lowered.steps[1].op,
        HostLoweredTransformPlanOp::AddLiteralColumn { .. }
    ));
    assert!(matches!(
        lowered.steps[2].op,
        HostLoweredTransformPlanOp::FilterExpr { .. }
    ));
    Ok(())
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "negative plan matrix routes every result through the exact error-code assertion helper"
    )
)]
fn invalid_declarative_plans_fail_closed_before_lowering() {
    let policy = DeclarativePluginRuntimePolicy::default_declarative(standard_limits());
    let mut unsupported_policy =
        DeclarativePluginRuntimePolicy::default_declarative(standard_limits());
    unsupported_policy.supported_plan_ops = vec![TransformPlanOpKind::RenameColumn];
    let unsupported = TransformPlan {
        steps: vec![TransformPlanStep {
            id: "literal-step".to_string(),
            op: TransformPlanOp::AddLiteralColumn {
                name: "added".to_string(),
                value: AbiValue::String("value".to_string()),
            },
        }],
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    };
    assert_result_error_code(
        validate_and_lower_declarative_plan(&unsupported, &unsupported_policy),
        AbiErrorCode::UnsupportedOperation,
    );

    let duplicate_step = TransformPlan {
        steps: vec![
            TransformPlanStep {
                id: "duplicate".to_string(),
                op: TransformPlanOp::RemoveColumn {
                    name: "a".to_string(),
                },
            },
            TransformPlanStep {
                id: "duplicate".to_string(),
                op: TransformPlanOp::RemoveColumn {
                    name: "b".to_string(),
                },
            },
        ],
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    };
    assert_result_error_code(
        validate_and_lower_declarative_plan(&duplicate_step, &policy),
        AbiErrorCode::InvalidParameters,
    );

    let mut small_policy = DeclarativePluginRuntimePolicy::default_declarative(small_limits());
    small_policy.limits.max_name_bytes = standard_limits().max_name_bytes;
    assert_result_error_code(
        validate_and_lower_declarative_plan(&duplicate_step, &small_policy),
        AbiErrorCode::LimitExceeded,
    );

    let mut capability_escalation = declarative_rename_plan();
    capability_escalation.required_capabilities = vec![
        ProviderCapability::PureTransformPlan,
        ProviderCapability::Network,
    ];
    assert_result_error_code(
        validate_and_lower_declarative_plan(&capability_escalation, &policy),
        AbiErrorCode::CapabilityDenied,
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "negative schema matrix routes every result through the exact error-code assertion helper"
    )
)]
fn invalid_declarative_schema_plans_fail_closed_before_lowering() {
    let policy = DeclarativePluginRuntimePolicy::default_declarative(standard_limits());
    let schema = input_schema();
    let missing_project_column = TransformPlan {
        steps: vec![TransformPlanStep {
            id: "project-step".to_string(),
            op: TransformPlanOp::Project {
                expressions: vec![seaglass_registry_model::PlanExpression {
                    output_name: "missing".to_string(),
                    expression: "missing".to_string(),
                }],
            },
        }],
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    };
    assert_result_error_code(
        validate_and_lower_declarative_plan_with_schema(&missing_project_column, &policy, &schema),
        AbiErrorCode::InvalidSchema,
    );

    let invalid_filter = TransformPlan {
        steps: vec![TransformPlanStep {
            id: "filter-step".to_string(),
            op: TransformPlanOp::FilterExpr {
                expression: "old contains value".to_string(),
            },
        }],
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    };
    assert_result_error_code(
        validate_and_lower_declarative_plan_with_schema(&invalid_filter, &policy, &schema),
        AbiErrorCode::UnsupportedOperation,
    );
}

fn declarative_rename_plan() -> TransformPlan {
    TransformPlan {
        steps: vec![TransformPlanStep {
            id: "rename-step".to_string(),
            op: TransformPlanOp::RenameColumn {
                from: "old".to_string(),
                to: "new".to_string(),
            },
        }],
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    }
}

#[test]
fn host_policy_allows_minimal_plan_and_redacts_sensitive_denials() {
    let host_policy = HostPluginPolicy::declarative_only(standard_limits());
    let allowed = HostCapabilityAdmission {
        manifest_capabilities: &[ProviderCapability::PureTransformPlan],
        surface_capabilities: &[ProviderCapability::PureTransformPlan],
        request_capabilities: &[ProviderCapability::PureTransformPlan],
        host_policy: &host_policy,
    };
    assert!(admit_host_capabilities(allowed).is_ok());

    let denied = HostCapabilityAdmission {
        manifest_capabilities: &[
            ProviderCapability::PureTransformPlan,
            ProviderCapability::CredentialRef,
        ],
        surface_capabilities: &[ProviderCapability::CredentialRef],
        request_capabilities: &[ProviderCapability::CredentialRef],
        host_policy: &host_policy,
    };
    let error = admit_host_capabilities(denied).err();
    assert_eq!(
        error.as_ref().map(|error| error.code),
        Some(AbiErrorCode::CapabilityDenied)
    );
    let message = error.map(|error| error.message).unwrap_or_default();
    assert!(message.contains("CredentialRef"));
    assert!(!message.contains("secret-token"));
    assert!(!message.contains("payload"));
}

#[derive(Default)]
struct FakeProviderCall {
    called: bool,
}

impl FakeProviderCall {
    fn invoke(&mut self) {
        self.called = true;
    }
}

#[test]
fn host_policy_denies_before_provider_invocation() {
    let host_policy = HostPluginPolicy::declarative_only(standard_limits());
    let denied = HostCapabilityAdmission {
        manifest_capabilities: &[ProviderCapability::SourceRead],
        surface_capabilities: &[ProviderCapability::SourceRead],
        request_capabilities: &[ProviderCapability::SourceRead],
        host_policy: &host_policy,
    };
    let mut fake = FakeProviderCall::default();
    let result = invoke_fake_provider_after_admission(denied, &mut fake);

    assert_result_error_code(result, AbiErrorCode::CapabilityDenied);
    assert!(!fake.called);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "command-value limit matrix routes every result through the exact error-code assertion helper"
    )
)]
fn host_policy_enforces_command_value_limits() {
    let command_limits = PluginCommandLimits {
        max_chain_length: TEST_SMALL_CHAIN_LIMIT,
        max_nesting_depth: TEST_SMALL_NESTING_LIMIT,
        max_batch_values: TEST_SMALL_BATCH_LIMIT,
    };
    let mut chain_object = BTreeMap::new();
    chain_object.insert(
        "chain".to_string(),
        AbiValue::Array(vec![AbiValue::Null, AbiValue::Null]),
    );
    assert_result_error_code(
        validate_plugin_value_bounds(&AbiValue::Object(chain_object), command_limits),
        AbiErrorCode::LimitExceeded,
    );
    assert_result_error_code(
        validate_plugin_value_bounds(
            &AbiValue::Array(vec![AbiValue::Null, AbiValue::Null]),
            command_limits,
        ),
        AbiErrorCode::LimitExceeded,
    );

    let mut nested = BTreeMap::new();
    nested.insert("child".to_string(), AbiValue::Array(vec![AbiValue::Null]));
    let mut root = BTreeMap::new();
    root.insert("nested".to_string(), AbiValue::Object(nested));
    assert_result_error_code(
        validate_plugin_value_bounds(&AbiValue::Object(root), command_limits),
        AbiErrorCode::LimitExceeded,
    );
}

#[test]
fn host_policy_enforces_host_and_runtime_budget_limits() -> TestResult {
    let host_policy = HostPluginPolicy::declarative_only(host_limit_fixture());
    assert_result_error_code(
        validate_host_manifest_bounds(&sample_manifest(), &host_policy),
        AbiErrorCode::LimitExceeded,
    );
    assert_result_error_code(
        validate_host_parameter_bounds(&rename_schema(), &host_policy),
        AbiErrorCode::LimitExceeded,
    );
    assert_result_error_code(
        validate_host_plan_bounds(&declarative_rename_plan(), &host_policy),
        AbiErrorCode::LimitExceeded,
    );
    assert_result_error_code(
        validate_host_payload_bounds(
            &DataPlanePayload {
                format: DataPlaneFormat::Parquet,
                bytes: Some(vec![0, 0]),
                artifact_ref: None,
                row_count: Some(TEST_OVER_LIMIT_COUNT),
                byte_count: TEST_OVER_LIMIT_COUNT,
                schema_hash: "schema".to_string(),
                data_hash: "data".to_string(),
            },
            &host_policy,
        ),
        AbiErrorCode::LimitExceeded,
    );

    assert_result_error_code(
        validate_runtime_budgets(PluginRuntimeBudgets::unconfigured()),
        AbiErrorCode::LimitExceeded,
    );
    assert_result_error_code(
        validate_runtime_budgets(PluginRuntimeBudgets {
            timeout_ms: Some(0),
            fuel_units: Some(TEST_FUEL_UNITS),
            memory_bytes: Some(TEST_MEMORY_BYTES),
            output_bytes: Some(TEST_OUTPUT_BYTES),
        }),
        AbiErrorCode::LimitExceeded,
    );
    assert_result_error_code(
        validate_runtime_budgets(PluginRuntimeBudgets {
            timeout_ms: Some(TEST_TIMEOUT_MS),
            fuel_units: None,
            memory_bytes: Some(TEST_MEMORY_BYTES),
            output_bytes: Some(TEST_OUTPUT_BYTES),
        }),
        AbiErrorCode::LimitExceeded,
    );
    let bounded_budgets = PluginRuntimeBudgets {
        timeout_ms: Some(TEST_TIMEOUT_MS),
        fuel_units: Some(TEST_FUEL_UNITS),
        memory_bytes: Some(TEST_MEMORY_BYTES),
        output_bytes: Some(TEST_OUTPUT_BYTES),
    };
    let budget_identity = runtime_budget_policy_identity(bounded_budgets).map_err(test_error)?;
    let repeated_identity = runtime_budget_policy_identity(bounded_budgets).map_err(test_error)?;
    assert!(validate_runtime_budgets(bounded_budgets).is_ok());
    assert!(budget_identity.starts_with("plugin-runtime-budget-policy:blake3:"));
    assert_eq!(budget_identity, repeated_identity);
    assert!(HostPluginPolicy::declarative_only(standard_limits())
        .with_runtime_budgets(bounded_budgets)
        .is_ok());
    Ok(())
}

fn invoke_fake_provider_after_admission(
    admission: HostCapabilityAdmission<'_>,
    fake: &mut FakeProviderCall,
) -> Result<(), seaglass_registry_model::AbiError> {
    admit_host_capabilities(admission)?;
    fake.invoke();
    Ok(())
}

fn assert_result_error_code<T>(
    result: Result<T, seaglass_registry_model::AbiError>,
    expected: AbiErrorCode,
) {
    let error_code = result.err().map(|error| error.code);
    assert_eq!(error_code, Some(expected));
}

#[test]
fn validate_and_receipt_models_round_trip() -> TestResult {
    validate_models_round_trip()?;
    data_plane_payload_round_trip()?;
    execution_receipt_round_trip()?;
    Ok(())
}

fn validate_models_round_trip() -> TestResult {
    let request = ValidateRequest {
        provider: "builtin".to_string(),
        operation: "rename_column".to_string(),
        params: BTreeMap::new(),
        input_schema: input_schema(),
        limits: AbiLimits {
            max_name_bytes: 128,
            max_parameters: 32,
            max_plan_depth: 16,
            max_plan_steps: 256,
            max_payload_bytes: 1_048_576,
            max_rows: 10_000,
            max_endpoint_bytes: 512,
        },
        allowed_capabilities: vec![ProviderCapability::PureTransformPlan],
    };
    let request_json = serde_json::to_string(&request)?;
    assert_eq!(
        serde_json::from_str::<ValidateRequest>(&request_json)?,
        request
    );

    let response = ValidateResponse {
        valid: true,
        output_schema: Some(input_schema()),
        diagnostics: Vec::new(),
        requested_capabilities: vec![ProviderCapability::PureTransformPlan],
    };
    let response_json = serde_json::to_string(&response)?;
    assert_eq!(
        serde_json::from_str::<ValidateResponse>(&response_json)?,
        response
    );
    Ok(())
}

fn data_plane_payload_round_trip() -> TestResult {
    let payload = DataPlanePayload {
        format: DataPlaneFormat::Parquet,
        bytes: None,
        artifact_ref: Some("artifact://host/abc".to_string()),
        row_count: Some(3),
        byte_count: 256,
        schema_hash: "schema-hash".to_string(),
        data_hash: "data-hash".to_string(),
    };
    let payload_json = serde_json::to_string(&payload)?;
    assert_eq!(
        serde_json::from_str::<DataPlanePayload>(&payload_json)?,
        payload
    );
    Ok(())
}

fn execution_receipt_round_trip() -> TestResult {
    let receipt = ExecutionReceipt {
        provider: "builtin".to_string(),
        provider_version: "1.0.0".to_string(),
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        operation: "rename_column".to_string(),
        mode: ExecutionMode::PlanLowered,
        product_kind: Some(ProductKind::DeclarativeTransformPlanProvider),
        artifact_fingerprint: Some("blake3:artifact".to_string()),
        manifest_fingerprint: Some("blake3:manifest".to_string()),
        policy_fingerprint: Some("blake3:policy".to_string()),
        runtime_budget_identity: Some("plugin-runtime-budget-policy:blake3:budget".to_string()),
        adapter_fingerprint: Some("blake3:adapter".to_string()),
        params_hash: "params-hash".to_string(),
        input_schema_hash: Some("input-schema".to_string()),
        input_data_hash: Some("input-data".to_string()),
        plan_hash: Some("plan-hash".to_string()),
        runner_hash: None,
        output_schema_hash: Some("output-schema".to_string()),
        output_data_hash: Some("output-data".to_string()),
        capabilities_used: vec![ProviderCapability::PureTransformPlan],
        cache_decision: CacheDecision::Miss,
        cache_denial_reason: None,
        endpoint_ref: None,
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status: ExecutionReceiptStatus::Succeeded,
        diagnostics: Vec::new(),
        provenance_edges: Vec::new(),
    };
    assert_eq!(receipt.capabilities_used.len(), 1);
    let receipt_json = serde_json::to_string(&receipt)?;
    assert_eq!(
        serde_json::from_str::<ExecutionReceipt>(&receipt_json)?,
        receipt
    );
    Ok(())
}

#[test]
fn compatibility_mapping_preserves_existing_registry_metadata() {
    let mode_parameter = ParameterDef {
        name: "mode".to_string(),
        param_type: ParameterType::Enum {
            options: vec!["first".to_string(), "last".to_string()],
        },
        required: false,
        default_value: Some("first".to_string()),
        description: "Selection mode".to_string(),
        validation: None,
        ui_hint: seaglass_registry_model::UiHint::TextField,
    };
    let mut metadata = TransformationMetadata::new(
        "choose",
        vec![
            ParameterDef::required("column", ParameterType::Column),
            mode_parameter,
        ],
    );
    metadata.description = "Choose a value".to_string();

    let operation = operation_metadata_from_registry_metadata(&metadata);

    assert_eq!(operation.name, "choose");
    assert_eq!(operation.display_name, "choose");
    assert_eq!(operation.description, "Choose a value");
    assert_eq!(operation.input_schema, TableSchemaRef::Any);
    assert_eq!(operation.output_schema, TableSchemaRef::SameAsInput);
    assert_eq!(
        operation.capabilities,
        vec![ProviderCapability::PureTransformPlan]
    );
    assert!(operation.deterministic);
    assert!(!operation.parameter_schema.allow_extra);
    assert_eq!(operation.parameter_schema.fields.len(), 2);
    assert_eq!(operation.parameter_schema.fields[0].name, "column");
    assert_eq!(
        operation.parameter_schema.fields[0].value_type,
        ParameterValueType::Column
    );
    assert!(operation.parameter_schema.fields[0].required);
    assert_eq!(operation.parameter_schema.fields[1].name, "mode");
    assert_eq!(
        operation.parameter_schema.fields[1].value_type,
        ParameterValueType::Enum(vec!["first".to_string(), "last".to_string()])
    );
    assert_eq!(
        operation.parameter_schema.fields[1].default_value,
        Some(AbiValue::String("first".to_string()))
    );
}

fn small_limits() -> AbiLimits {
    AbiLimits {
        max_name_bytes: 8,
        max_parameters: 1,
        max_plan_depth: 1,
        max_plan_steps: 1,
        max_payload_bytes: 4,
        max_rows: 1,
        max_endpoint_bytes: 8,
    }
}

fn assert_limit_error(result: Result<(), seaglass_registry_model::AbiError>) {
    let error_code = result.err().map(|error| error.code);
    assert_eq!(error_code, Some(AbiErrorCode::LimitExceeded));
}

#[test]
fn negative_abi_limit_tests_cover_names_parameters_plans_payloads_and_endpoints() {
    let abi_bounds = small_limits();

    assert_manifest_limit_errors(abi_bounds);
    assert_schema_limit_errors(abi_bounds);
    assert_plan_limit_errors(abi_bounds);
    assert_payload_limit_errors(abi_bounds);
}

fn assert_manifest_limit_errors(abi_bounds: AbiLimits) {
    let mut manifest = sample_manifest();
    manifest.provider.name = "provider-name-is-too-long".to_string();
    assert_limit_error(validate_plugin_manifest(&manifest, abi_bounds));
}

fn assert_schema_limit_errors(abi_bounds: AbiLimits) {
    let schema = ParameterSchema {
        fields: vec![
            ParameterField {
                name: "one".to_string(),
                value_type: ParameterValueType::String,
                required: true,
                description: String::new(),
                default_value: None,
            },
            ParameterField {
                name: "two".to_string(),
                value_type: ParameterValueType::String,
                required: true,
                description: String::new(),
                default_value: None,
            },
        ],
        allow_extra: false,
    };
    assert_eq!(schema.fields.len(), 2);
    assert!(!schema.allow_extra);
    assert_limit_error(validate_parameter_schema(&schema, abi_bounds));
}

fn assert_plan_limit_errors(abi_bounds: AbiLimits) {
    let deep_plan = TransformPlan {
        steps: vec![TransformPlanStep {
            id: "step".to_string(),
            op: TransformPlanOp::RemoveColumn {
                name: "old".to_string(),
            },
        }],
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    };
    assert_eq!(deep_plan.steps.len(), 1);
    assert!(!deep_plan.required_capabilities.is_empty());
    assert_limit_error(validate_transform_plan(
        &deep_plan,
        AbiLimits {
            max_plan_depth: 0,
            ..abi_bounds
        },
    ));

    let long_chain = TransformPlan {
        steps: vec![
            TransformPlanStep {
                id: "one".to_string(),
                op: TransformPlanOp::RemoveColumn {
                    name: "a".to_string(),
                },
            },
            TransformPlanStep {
                id: "two".to_string(),
                op: TransformPlanOp::RemoveColumn {
                    name: "b".to_string(),
                },
            },
        ],
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    };
    assert_eq!(long_chain.steps.len(), 2);
    assert_limit_error(validate_transform_plan(&long_chain, abi_bounds));
}

fn assert_payload_limit_errors(abi_bounds: AbiLimits) {
    let payload_over_limit_bytes = DataPlanePayload {
        format: DataPlaneFormat::ArrowIpc,
        bytes: Some(vec![1, 2, 3, 4, 5]),
        artifact_ref: None,
        row_count: Some(2),
        byte_count: 5,
        schema_hash: "schema".to_string(),
        data_hash: "data".to_string(),
    };
    assert_eq!(payload_over_limit_bytes.byte_count, 5);
    assert!(payload_over_limit_bytes.bytes.is_some());
    assert_limit_error(validate_data_plane_payload(
        &payload_over_limit_bytes,
        abi_bounds,
    ));

    let endpoint_ref_payload = DataPlanePayload {
        format: DataPlaneFormat::Parquet,
        bytes: None,
        artifact_ref: Some("artifact-ref-is-too-long".to_string()),
        row_count: Some(1),
        byte_count: 4,
        schema_hash: "schema".to_string(),
        data_hash: "data".to_string(),
    };
    assert_limit_error(validate_data_plane_payload(
        &endpoint_ref_payload,
        abi_bounds,
    ));
}

#[test]
fn negative_abi_capability_test_denies_unsupported_requests() {
    let denied = validate_capabilities(
        &[ProviderCapability::FilesystemWrite],
        &[ProviderCapability::PureTransformPlan],
    );

    assert_eq!(
        denied.as_ref().err().map(|error| error.code),
        Some(AbiErrorCode::CapabilityDenied)
    );
    assert!(denied
        .as_ref()
        .err()
        .is_some_and(|error| error.message.contains("FilesystemWrite")));
}

#[test]
fn authority_policy_denies_sensitive_capabilities_until_explicitly_allowed() {
    let sensitive = [
        ProviderCapability::FilesystemRead,
        ProviderCapability::FilesystemWrite,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
        ProviderCapability::Clock,
        ProviderCapability::CacheRead,
        ProviderCapability::CacheWrite,
        ProviderCapability::SourceRead,
        ProviderCapability::SinkWrite,
    ];

    for capability in sensitive {
        let denied = validate_capabilities(&[capability], &[ProviderCapability::PureTransformPlan]);
        assert_eq!(
            denied.as_ref().err().map(|error| error.code),
            Some(AbiErrorCode::CapabilityDenied)
        );
    }

    assert!(validate_capabilities(&sensitive, &sensitive).is_ok());
}
