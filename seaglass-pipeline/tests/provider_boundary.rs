#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::{Column, DataFrame};
use seaglass_connector_duckdb::LocalDuckDbIoProvider;
use seaglass_connector_http_webhook::{
    HttpWebhookClient, HttpWebhookConnectorPolicy, HttpWebhookIoProvider, HttpWebhookMaterial,
    HttpWebhookPolicyOptions, HttpWebhookRequestTarget,
};
use seaglass_connector_local_file::LocalFileIoProvider;
use seaglass_connector_postgres::{
    PostgresBasePolicy, PostgresClient, PostgresConnectorPolicy, PostgresIncrementalShape,
    PostgresIoProvider, PostgresMaterial, PostgresMaterializedRows, PostgresReadShape,
    PostgresRequestTarget, PostgresWriteShape,
};
use seaglass_connector_s3::{
    S3ConnectorPolicy, S3InventoryEntry, S3ObjectMaterial, S3ObjectStoreClient,
    S3ObjectStoreIoProvider, S3ObjectTarget, S3ObjectWrite, S3PrefixInventoryMaterial,
    S3PrefixInventoryQuery,
};
use seaglass_connector_sqlite::LocalSqliteIoProvider;
use seaglass_pipeline::executor::transformations::schema_ops::TransformPlanBackend;
use seaglass_pipeline::provider_boundary::{
    cache_decision_for_capabilities, cache_eligibility_for_capabilities, dispatch_pipeline_sink,
    dispatch_pipeline_source, execute_provider_transform, redacted_reference_hash,
    requires_pure_transform_plan, resolve_pipeline_sink, resolve_pipeline_source,
    resolve_pipeline_transform, select_provider_transform_route, PipelineSinkDispatch,
    PipelineSourceDispatch, ProviderEndpointInvocation, ProviderExecutionIdentity,
    ProviderOperationRegistry, ProviderTransformPlanner, ProviderTransformPolicy,
    ProviderTransformRoute,
};
use seaglass_registry_model::{
    AbiDataType, AbiLimits, AbiValue, CacheDecision, CacheDenialReason, DataPlaneFormat,
    DataPlanePayload, EndpointMetadata, EndpointMode, ExecutionMode, FieldSchema, HostPluginPolicy,
    OperationMetadata, ParameterSchema, PlanRequest, PlanResponse, PluginManifest, ProductKind,
    ProviderAdapterKind, ProviderCapability, ProviderDispatchError, ProviderEndpointDispatcher,
    ProviderEndpointPolicy, ProviderEndpointRegistry, ProviderMetadata, SinkRequest, SourceRequest,
    TableSchema, TableSchemaRef, TransformPlan, TransformPlanOp, TransformPlanStep,
    ValidateRequest, ValidateResponse, PLUGIN_ABI_VERSION,
};
use seaglass_transform_registry::{dry_run_plugin_sink_declaration, AbiProviderRegistry};
use seaglass_types::pipeline::transformation::Transformation;
use std::collections::{BTreeMap, HashMap};

const NODE_ID: &str = "node-a";
const OP_RENAME: &str = "RenameColumn";
const OP_REMOVE: &str = "RemoveColumn";
const PROVIDER_A: &str = "fixture-provider-a";
const PROVIDER_B: &str = "fixture-provider-b";
const PROVIDER_VERSION: &str = "1.0.0";
const COLUMN_FROM: &str = "old";
const COLUMN_TO: &str = "new";
const PARAM_NEW_NAME: &str = "new_name";
const PIPELINE_COLUMN_PARAM: &str = "__seaglass_column";
const PIPELINE_TEST_ROWS: usize = 2;
const MAX_INLINE_PROVIDER_ROUTE_BYTES: usize = std::mem::size_of::<(usize, usize)>();
const PLUGIN_ARTIFACT_HASH: &str = "blake3:artifact-a";
const POLICY_FINGERPRINT: &str = "blake3:policy-a";
const RUNNER_FINGERPRINT: &str = "blake3:runner-a";
const RUNTIME_BUDGET_IDENTITY: &str = "plugin-runtime-budget-policy:blake3:budget-a";
const ADAPTER_FINGERPRINT: &str = "blake3:adapter-a";
const INPUT_SCHEMA_HASH: &str = "blake3:input-schema-a";
const INPUT_DATA_HASH: &str = "blake3:input-data-a";
const OUTPUT_SCHEMA_HASH: &str = "blake3:output-schema-a";
const OUTPUT_DATA_HASH: &str = "blake3:output-data-a";
const SECRET_CREDENTIAL_REF: &str = "cred://fixture/raw-secret-token";

struct RegistryView<'a>(&'a AbiProviderRegistry);

impl ProviderOperationRegistry for RegistryView<'_> {
    fn resolve_operation(&self, operation: &str) -> Option<(PluginManifest, OperationMetadata)> {
        self.0.resolve_operation(operation)
    }
}

impl ProviderEndpointRegistry for RegistryView<'_> {
    fn resolve_source_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        self.0.resolve_source_endpoint(provider, endpoint)
    }

    fn resolve_sink_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        self.0.resolve_sink_endpoint(provider, endpoint)
    }

    fn resolve_transform_endpoint(
        &self,
        _provider: &str,
        _endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        None
    }
}

struct LocalProviderDispatcher<'a>(&'a LocalFileIoProvider);

impl ProviderEndpointDispatcher for LocalProviderDispatcher<'_> {
    fn source(
        &self,
        request: SourceRequest,
    ) -> Result<seaglass_registry_model::SourceResponse, ProviderDispatchError> {
        self.0
            .source(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn sink(
        &self,
        request: SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, ProviderDispatchError> {
        self.0
            .sink(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn transform(
        &self,
        _request: seaglass_registry_model::TransformRequest,
    ) -> Result<seaglass_registry_model::TransformResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("transform unsupported"))
    }
}

#[derive(Debug, Clone)]
struct FakeTransformPlanner {
    plan: Option<TransformPlan>,
    validate_ok: bool,
    validate_calls: std::sync::Arc<std::sync::Mutex<Vec<ValidateRequest>>>,
    plan_calls: std::sync::Arc<std::sync::Mutex<Vec<PlanRequest>>>,
}

impl FakeTransformPlanner {
    fn accepting(plan: TransformPlan) -> Self {
        Self {
            plan: Some(plan),
            validate_ok: true,
            validate_calls: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            plan_calls: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
        }
    }

    fn rejecting(plan: TransformPlan) -> Self {
        Self {
            plan: Some(plan),
            validate_ok: false,
            validate_calls: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            plan_calls: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
        }
    }

    fn call_counts(&self) -> (usize, usize) {
        let validate_count = self
            .validate_calls
            .lock()
            .expect("validate calls lock")
            .len();
        let plan_count = self.plan_calls.lock().expect("plan calls lock").len();
        (validate_count, plan_count)
    }

    fn validate_requests(&self) -> Vec<ValidateRequest> {
        self.validate_calls
            .lock()
            .expect("validate calls lock")
            .clone()
    }

    fn plan_requests(&self) -> Vec<PlanRequest> {
        self.plan_calls.lock().expect("plan calls lock").clone()
    }
}

impl ProviderTransformPlanner for FakeTransformPlanner {
    fn validate(
        &self,
        request: ValidateRequest,
    ) -> Result<ValidateResponse, ProviderDispatchError> {
        self.validate_calls
            .lock()
            .expect("validate calls lock")
            .push(request);
        Ok(ValidateResponse {
            valid: self.validate_ok,
            output_schema: Some(input_schema()),
            diagnostics: Vec::new(),
            requested_capabilities: vec![ProviderCapability::PureTransformPlan],
        })
    }

    fn plan(&self, request: PlanRequest) -> Result<PlanResponse, ProviderDispatchError> {
        self.plan_calls
            .lock()
            .expect("plan calls lock")
            .push(request);
        Ok(PlanResponse {
            plan: self.plan.clone(),
            diagnostics: Vec::new(),
        })
    }
}

struct LocalDuckDbDispatcher<'a>(&'a LocalDuckDbIoProvider);

impl ProviderEndpointDispatcher for LocalDuckDbDispatcher<'_> {
    fn source(
        &self,
        request: SourceRequest,
    ) -> Result<seaglass_registry_model::SourceResponse, ProviderDispatchError> {
        self.0
            .source(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn sink(
        &self,
        request: SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, ProviderDispatchError> {
        self.0
            .sink(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn transform(
        &self,
        _request: seaglass_registry_model::TransformRequest,
    ) -> Result<seaglass_registry_model::TransformResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("transform unsupported"))
    }
}

struct LocalSqliteDispatcher<'a>(&'a LocalSqliteIoProvider);

impl ProviderEndpointDispatcher for LocalSqliteDispatcher<'_> {
    fn source(
        &self,
        request: SourceRequest,
    ) -> Result<seaglass_registry_model::SourceResponse, ProviderDispatchError> {
        self.0
            .source(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn sink(
        &self,
        request: SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, ProviderDispatchError> {
        self.0
            .sink(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn transform(
        &self,
        _request: seaglass_registry_model::TransformRequest,
    ) -> Result<seaglass_registry_model::TransformResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("transform unsupported"))
    }
}

#[derive(Debug, Clone, Default)]
struct PipelineS3Client {
    objects: std::sync::Arc<std::sync::Mutex<BTreeMap<String, S3ObjectMaterial>>>,
}

impl PipelineS3Client {
    fn key(endpoint: &str, bucket: &str, key: &str) -> String {
        format!("{endpoint}|{bucket}|{key}")
    }

    fn insert(&self, endpoint: &str, bucket: &str, key: &str, bytes: Vec<u8>) {
        self.objects.lock().expect("pipeline s3 lock").insert(
            Self::key(endpoint, bucket, key),
            S3ObjectMaterial {
                bytes,
                etag: Some("etag-pipeline".to_string()),
                version: Some("v1".to_string()),
            },
        );
    }
}

impl S3ObjectStoreClient for PipelineS3Client {
    fn get_object(
        &self,
        target: S3ObjectTarget<'_>,
    ) -> Result<S3ObjectMaterial, seaglass_transform_registry::TransformRegistryError> {
        self.objects
            .lock()
            .expect("pipeline s3 lock")
            .get(&Self::key(target.endpoint, target.bucket, target.key))
            .cloned()
            .ok_or_else(|| {
                seaglass_transform_registry::TransformRegistryError::LocalEndpointFailed {
                    function: "s3 source".to_string(),
                    reason: "object not found".to_string(),
                }
            })
    }

    fn put_object(
        &self,
        write: S3ObjectWrite<'_>,
    ) -> Result<S3ObjectMaterial, seaglass_transform_registry::TransformRegistryError> {
        let object_key = Self::key(write.target.endpoint, write.target.bucket, write.target.key);
        let mut objects = self.objects.lock().expect("pipeline s3 lock");
        if write.is_create_new && objects.contains_key(&object_key) {
            return Err(
                seaglass_transform_registry::TransformRegistryError::LocalEndpointDenied {
                    function: "s3 sink".to_string(),
                    reason: "object already exists".to_string(),
                },
            );
        }
        let material = S3ObjectMaterial {
            bytes: write.bytes.to_vec(),
            etag: Some("etag-written".to_string()),
            version: Some("v2".to_string()),
        };
        objects.insert(object_key, material.clone());
        Ok(material)
    }

    fn list_prefix_inventory(
        &self,
        query: S3PrefixInventoryQuery<'_>,
    ) -> Result<S3PrefixInventoryMaterial, seaglass_transform_registry::TransformRegistryError>
    {
        let object_prefix = format!("{}|{}|", query.endpoint, query.bucket);
        let mut entries =
            self.objects
                .lock()
                .expect("pipeline s3 lock")
                .iter()
                .filter_map(|(target, material)| {
                    let key = target.strip_prefix(&object_prefix)?;
                    if !key.starts_with(query.prefix)
                        || query.continuation_after.is_some_and(|offset| key <= offset)
                    {
                        return None;
                    }
                    Some(S3InventoryEntry {
                        key: key.to_string(),
                        size_bytes: material.bytes.len() as u64,
                        etag_hash: material
                            .etag
                            .as_deref()
                            .map(|etag| blake3::hash(etag.as_bytes()).to_hex()[..16].to_string()),
                        version_hash: material.version.as_deref().map(|version| {
                            blake3::hash(version.as_bytes()).to_hex()[..16].to_string()
                        }),
                    })
                })
                .collect::<Vec<_>>();
        entries.sort_by(|left, right| left.key.cmp(&right.key));
        let requested = usize::try_from(query.max_objects).map_err(|error| {
            seaglass_transform_registry::TransformRegistryError::LocalEndpointFailed {
                function: "s3 inventory".to_string(),
                reason: error.to_string(),
            }
        })?;
        let is_truncated = entries.len() > requested;
        if is_truncated {
            entries.truncate(requested);
        }
        let total_size_bytes = entries.iter().map(|entry| entry.size_bytes).sum();
        let next_continuation_after_hash = if is_truncated {
            entries
                .last()
                .map(|entry| blake3::hash(entry.key.as_bytes()).to_hex()[..16].to_string())
        } else {
            None
        };
        Ok(S3PrefixInventoryMaterial {
            object_count: entries.len() as u64,
            total_size_bytes,
            is_truncated,
            continuation_after_hash: query
                .continuation_after
                .map(|offset| blake3::hash(offset.as_bytes()).to_hex()[..16].to_string()),
            next_continuation_after_hash,
            entries,
        })
    }
}

#[derive(Debug, Clone, Default)]
struct PipelinePostgresClient {
    writes: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl PostgresClient for PipelinePostgresClient {
    fn read(
        &self,
        _target: &PostgresRequestTarget<'_>,
        _query: &PostgresReadShape<'_>,
        incremental: &PostgresIncrementalShape<'_>,
        _format: DataPlaneFormat,
    ) -> Result<PostgresMaterial, seaglass_transform_registry::TransformRegistryError> {
        let has_cursor_state = matches!(
            incremental,
            PostgresIncrementalShape::CursorWindow { .. }
                | PostgresIncrementalShape::BookmarkResume { .. }
        );
        Ok(PostgresMaterial {
            bytes: b"postgres-pipeline".to_vec(),
            row_count: Some(3),
            schema_hash: "pg-schema".to_string(),
            transaction_ref: None,
            bookmark_ref: has_cursor_state.then(|| "pg-bookmark:pipeline-next".to_string()),
            cursor_ref: has_cursor_state.then(|| "cursor:people:updated_at:next".to_string()),
        })
    }

    fn discover_schema(
        &self,
        _target: &PostgresRequestTarget<'_>,
        _table: &str,
    ) -> Result<
        seaglass_connector_postgres::PostgresSchemaDiscovery,
        seaglass_transform_registry::TransformRegistryError,
    > {
        Err(seaglass_transform_registry::local_endpoint_failed(
            "pipeline postgres schema discovery",
            "pipeline fixture does not provide schema discovery",
        ))
    }

    fn write(
        &self,
        _target: &PostgresRequestTarget<'_>,
        write: &PostgresWriteShape<'_>,
        rows: &PostgresMaterializedRows,
    ) -> Result<PostgresMaterial, seaglass_transform_registry::TransformRegistryError> {
        self.writes
            .lock()
            .expect("pipeline postgres write lock")
            .push(format!(
                "{}|{}|{}|{}",
                write.table,
                write.write_mode,
                write.conflict_policy,
                write
                    .conflict
                    .as_ref()
                    .map(|conflict| format!(
                        "{}:{}:{}:{}",
                        conflict.target,
                        conflict.key_columns.join(","),
                        conflict.action,
                        conflict.update_columns.join(",")
                    ))
                    .unwrap_or_else(|| "no-conflict".to_string())
            ));
        Ok(PostgresMaterial {
            bytes: Vec::new(),
            row_count: Some(rows.row_count),
            schema_hash: rows.schema_hash.clone(),
            transaction_ref: Some("pg-pipeline-tx".to_string()),
            bookmark_ref: None,
            cursor_ref: None,
        })
    }
}

struct PipelinePostgresDispatcher<'a>(&'a PostgresIoProvider<PipelinePostgresClient>);

impl ProviderEndpointDispatcher for PipelinePostgresDispatcher<'_> {
    fn source(
        &self,
        request: SourceRequest,
    ) -> Result<seaglass_registry_model::SourceResponse, ProviderDispatchError> {
        self.0
            .source(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn sink(
        &self,
        request: SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, ProviderDispatchError> {
        self.0
            .sink(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn transform(
        &self,
        _request: seaglass_registry_model::TransformRequest,
    ) -> Result<seaglass_registry_model::TransformResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("transform unsupported"))
    }
}

#[derive(Debug, Clone, Default)]
struct PipelineHttpWebhookClient;

impl HttpWebhookClient for PipelineHttpWebhookClient {
    fn read(
        &self,
        _target: &HttpWebhookRequestTarget<'_>,
        _format: DataPlaneFormat,
    ) -> Result<HttpWebhookMaterial, seaglass_transform_registry::TransformRegistryError> {
        Ok(HttpWebhookMaterial {
            bytes: br#"[{"id":1,"name":"Ada"},{"id":2,"name":"Grace"}]"#.to_vec(),
            status: 200,
            row_count: Some(2),
            schema_hash: "http-schema".to_string(),
            response_ref: Some("http-response-ref".to_string()),
            delivery_ref: None,
        })
    }

    fn deliver(
        &self,
        _target: &HttpWebhookRequestTarget<'_>,
        input: &DataPlanePayload,
    ) -> Result<HttpWebhookMaterial, seaglass_transform_registry::TransformRegistryError> {
        Ok(HttpWebhookMaterial {
            bytes: Vec::new(),
            status: 202,
            row_count: input.row_count,
            schema_hash: input.schema_hash.clone(),
            response_ref: Some("webhook-response-ref".to_string()),
            delivery_ref: Some("webhook-delivery-ref".to_string()),
        })
    }
}

struct PipelineHttpWebhookDispatcher<'a>(&'a HttpWebhookIoProvider<PipelineHttpWebhookClient>);

impl ProviderEndpointDispatcher for PipelineHttpWebhookDispatcher<'_> {
    fn source(
        &self,
        request: SourceRequest,
    ) -> Result<seaglass_registry_model::SourceResponse, ProviderDispatchError> {
        self.0
            .source(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn sink(
        &self,
        request: SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, ProviderDispatchError> {
        self.0
            .sink(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn transform(
        &self,
        _request: seaglass_registry_model::TransformRequest,
    ) -> Result<seaglass_registry_model::TransformResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("transform unsupported"))
    }
}

struct PipelineS3Dispatcher<'a>(&'a S3ObjectStoreIoProvider<PipelineS3Client>);

impl ProviderEndpointDispatcher for PipelineS3Dispatcher<'_> {
    fn source(
        &self,
        request: SourceRequest,
    ) -> Result<seaglass_registry_model::SourceResponse, ProviderDispatchError> {
        self.0
            .source(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn sink(
        &self,
        request: SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, ProviderDispatchError> {
        self.0
            .sink(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn transform(
        &self,
        _request: seaglass_registry_model::TransformRequest,
    ) -> Result<seaglass_registry_model::TransformResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("transform unsupported"))
    }
}

fn http_webhook_abi_limits() -> AbiLimits {
    AbiLimits {
        max_payload_bytes: 1024,
        max_endpoint_bytes: 256,
        max_parameters: 20,
        ..local_abi_limits()
    }
}

fn pipeline_http_webhook_provider() -> HttpWebhookIoProvider<PipelineHttpWebhookClient> {
    HttpWebhookIoProvider::new(
        PipelineHttpWebhookClient,
        HttpWebhookConnectorPolicy::new(HttpWebhookPolicyOptions {
            allowed_templates: vec!["customers-export".to_string(), "alerts-webhook".to_string()],
            allowed_endpoints: vec!["internal-api".to_string(), "ops-webhook".to_string()],
            allowed_methods: vec!["GET".to_string(), "POST".to_string()],
            allowed_content_types: vec!["application/json".to_string()],
            allowed_credential_refs: vec!["cred://http/internal-api".to_string()],
            allowed_retry_policies: vec!["bounded".to_string()],
            allowed_response_shapes: vec!["customers-json-v1".to_string()],
            allowed_response_envelopes: vec!["json_array".to_string()],
            allowed_response_contracts: vec!["customers-contract-v1".to_string()],
            allowed_pagination_modes: vec![
                "none".to_string(),
                "page_token".to_string(),
                "cursor".to_string(),
            ],
            allowed_page_handles: vec!["page-handle:customers:2".to_string()],
            accepted_statuses: vec![200, 202],
            max_request_bytes: 1024,
            max_response_bytes: 1024,
            max_shape_rows: 8,
            max_shaped_bytes: 1024,
            require_idempotency_key: true,
        }),
        http_webhook_abi_limits(),
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
    )
}

fn pipeline_http_webhook_params(
    template: &str,
    endpoint: &str,
    method: &str,
    sink: bool,
) -> BTreeMap<String, AbiValue> {
    let mut params = BTreeMap::new();
    params.insert(
        "template_id".to_string(),
        AbiValue::String(template.to_string()),
    );
    params.insert(
        "endpoint_id".to_string(),
        AbiValue::String(endpoint.to_string()),
    );
    params.insert("method".to_string(), AbiValue::String(method.to_string()));
    params.insert(
        "content_type".to_string(),
        AbiValue::String("application/json".to_string()),
    );
    params.insert(
        "format".to_string(),
        AbiValue::String("arrow_ipc".to_string()),
    );
    params.insert(
        "credential_ref".to_string(),
        AbiValue::String("cred://http/internal-api".to_string()),
    );
    params.insert(
        "retry_policy".to_string(),
        AbiValue::String("bounded".to_string()),
    );
    params.insert("timeout_ms".to_string(), AbiValue::I64(1500));
    if !sink {
        params.insert(
            "response_shape_id".to_string(),
            AbiValue::String("customers-json-v1".to_string()),
        );
        params.insert(
            "response_envelope".to_string(),
            AbiValue::String("json_array".to_string()),
        );
        params.insert(
            "response_schema_hash".to_string(),
            AbiValue::String("cb20c6291cda3984".to_string()),
        );
        params.insert("response_max_rows".to_string(), AbiValue::I64(8));
        params.insert(
            "response_contract_id".to_string(),
            AbiValue::String("customers-contract-v1".to_string()),
        );
        params.insert(
            "pagination_mode".to_string(),
            AbiValue::String("none".to_string()),
        );
    }
    if sink {
        params.insert(
            "idempotency_key".to_string(),
            AbiValue::String("http-pipeline-idem".to_string()),
        );
    }
    params
}

fn postgres_abi_limits() -> AbiLimits {
    AbiLimits {
        max_payload_bytes: 1024,
        max_endpoint_bytes: 256,
        max_parameters: 24,
        ..local_abi_limits()
    }
}

fn pipeline_postgres_provider() -> PostgresIoProvider<PipelinePostgresClient> {
    let mut policy = PostgresConnectorPolicy::new(PostgresBasePolicy {
        allowed_endpoints: vec!["postgres://warehouse.internal:5432".to_string()],
        allowed_databases: vec!["analytics".to_string()],
        allowed_schemas: vec!["public".to_string()],
        allowed_tables: vec!["people".to_string()],
        allowed_query_hashes: Vec::new(),
        allowed_credential_refs: vec!["cred://postgres/analytics".to_string()],
        allowed_tls_modes: vec!["require".to_string()],
        allowed_write_modes: vec![
            "append".to_string(),
            "overwrite".to_string(),
            "upsert".to_string(),
        ],
        allowed_conflict_policies: vec![
            "error".to_string(),
            "replace".to_string(),
            "upsert".to_string(),
        ],
        allowed_transaction_modes: vec!["single_transaction".to_string()],
    });
    policy
        .allowed_conflict_targets
        .push("people:id".to_string());
    policy
        .allowed_conflict_actions
        .push("update_columns".to_string());
    policy.allowed_conflict_actions.push("nothing".to_string());
    policy.allowed_key_columns.push("id".to_string());
    policy.allowed_update_columns.push("email".to_string());
    policy
        .allowed_incremental_modes
        .push("cursor_window".to_string());
    policy
        .allowed_incremental_modes
        .push("bookmark_resume".to_string());
    policy.allowed_cursor_columns.push("updated_at".to_string());
    policy.allowed_cursor_orderings.push("asc".to_string());
    policy
        .allowed_cursor_policy_versions
        .push("pg-cursor-policy-v1".to_string());
    policy.max_cursor_page_rows = 100;
    policy.max_cursor_pages = 1;
    PostgresIoProvider::new(
        PipelinePostgresClient::default(),
        policy,
        postgres_abi_limits(),
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
            ProviderCapability::TransactionalWrite,
        ],
    )
}

fn pipeline_postgres_params(table: &str, write: bool) -> BTreeMap<String, AbiValue> {
    let mut params = BTreeMap::new();
    params.insert(
        "endpoint_url".to_string(),
        AbiValue::String("postgres://warehouse.internal:5432".to_string()),
    );
    params.insert(
        "database".to_string(),
        AbiValue::String("analytics".to_string()),
    );
    params.insert("schema".to_string(), AbiValue::String("public".to_string()));
    params.insert("table".to_string(), AbiValue::String(table.to_string()));
    params.insert(
        "credential_ref".to_string(),
        AbiValue::String("cred://postgres/analytics".to_string()),
    );
    params.insert(
        "tls_mode".to_string(),
        AbiValue::String("require".to_string()),
    );
    params.insert(
        "format".to_string(),
        AbiValue::String("arrow_ipc".to_string()),
    );
    if write {
        params.insert(
            "write_mode".to_string(),
            AbiValue::String("append".to_string()),
        );
        params.insert(
            "conflict_policy".to_string(),
            AbiValue::String("error".to_string()),
        );
        params.insert(
            "transaction_mode".to_string(),
            AbiValue::String("single_transaction".to_string()),
        );
        params.insert(
            "idempotency_key".to_string(),
            AbiValue::String("pg-pipeline-idem".to_string()),
        );
    }
    params
}

fn pipeline_postgres_cursor_params(table: &str) -> BTreeMap<String, AbiValue> {
    let mut params = pipeline_postgres_params(table, false);
    params.insert(
        "incremental_mode".to_string(),
        AbiValue::String("cursor_window".to_string()),
    );
    params.insert(
        "cursor_column".to_string(),
        AbiValue::String("updated_at".to_string()),
    );
    params.insert(
        "cursor_order".to_string(),
        AbiValue::String("asc".to_string()),
    );
    params.insert("cursor_page_size".to_string(), AbiValue::I64(50));
    params.insert("cursor_max_pages".to_string(), AbiValue::I64(1));
    params.insert(
        "cursor_policy_version".to_string(),
        AbiValue::String("pg-cursor-policy-v1".to_string()),
    );
    params.insert(
        "cursor_start".to_string(),
        AbiValue::String("2026-05-12T00:00:00Z".to_string()),
    );
    params.insert(
        "cursor_end".to_string(),
        AbiValue::String("2026-05-12T01:00:00Z".to_string()),
    );
    params
}

fn pipeline_postgres_upsert_params(table: &str) -> BTreeMap<String, AbiValue> {
    let mut params = pipeline_postgres_params(table, true);
    params.insert(
        "write_mode".to_string(),
        AbiValue::String("upsert".to_string()),
    );
    params.insert(
        "conflict_policy".to_string(),
        AbiValue::String("upsert".to_string()),
    );
    params.insert(
        "conflict_target".to_string(),
        AbiValue::String("people:id".to_string()),
    );
    params.insert(
        "key_columns".to_string(),
        AbiValue::String("id".to_string()),
    );
    params.insert(
        "conflict_action".to_string(),
        AbiValue::String("update_columns".to_string()),
    );
    params.insert(
        "update_columns".to_string(),
        AbiValue::String("email".to_string()),
    );
    params
}

fn pipeline_s3_inventory_params(prefix: &str, max_objects: i64) -> BTreeMap<String, AbiValue> {
    let mut params = pipeline_s3_authority_params();
    params.insert("prefix".to_string(), AbiValue::String(prefix.to_string()));
    params.insert("max_objects".to_string(), AbiValue::I64(max_objects));
    params
}

fn pipeline_s3_incremental_params(prefix: &str, max_objects: i64) -> BTreeMap<String, AbiValue> {
    let mut params = pipeline_s3_inventory_params(prefix, max_objects);
    params.insert(
        "read_mode".to_string(),
        AbiValue::String("bookmark_resume".to_string()),
    );
    params.insert(
        "format".to_string(),
        AbiValue::String("parquet".to_string()),
    );
    params.insert("max_object_bytes".to_string(), AbiValue::I64(2048));
    params.insert("max_aggregate_bytes".to_string(), AbiValue::I64(4096));
    params.insert(
        "continuation_after".to_string(),
        AbiValue::String("datasets/input.parquet".to_string()),
    );
    params.insert(
        "bookmark_ref".to_string(),
        AbiValue::String("s3-bookmark:pipeline".to_string()),
    );
    params.insert(
        "policy_version".to_string(),
        AbiValue::String("pipeline-s3-policy-v1".to_string()),
    );
    params
}

fn pipeline_s3_parquet_object(ids: &[i64]) -> Vec<u8> {
    let mut frame = DataFrame::new_infer_height(vec![Column::new("id".into(), ids)])
        .expect("pipeline S3 object table builds");
    let mut bytes = Vec::new();
    polars::prelude::ParquetWriter::new(&mut bytes)
        .with_compression(polars::prelude::ParquetCompression::Snappy)
        .finish(&mut frame)
        .expect("pipeline S3 object encodes as Parquet");
    bytes
}

fn pipeline_s3_params(key: &str, write_mode: Option<&str>) -> BTreeMap<String, AbiValue> {
    let mut params = pipeline_s3_authority_params();
    params.insert("key".to_string(), AbiValue::String(key.to_string()));
    params.insert(
        "format".to_string(),
        AbiValue::String("parquet".to_string()),
    );
    if let Some(mode) = write_mode {
        params.insert("write_mode".to_string(), AbiValue::String(mode.to_string()));
        params.insert(
            "idempotency_key".to_string(),
            AbiValue::String("pipeline-idem".to_string()),
        );
    }
    params
}

fn pipeline_s3_authority_params() -> BTreeMap<String, AbiValue> {
    let mut params = BTreeMap::new();
    params.insert(
        "endpoint_url".to_string(),
        AbiValue::String("https://minio.local".to_string()),
    );
    params.insert(
        "region".to_string(),
        AbiValue::String("us-test-1".to_string()),
    );
    params.insert(
        "bucket".to_string(),
        AbiValue::String("approved-bucket".to_string()),
    );
    params.insert(
        "credential_ref".to_string(),
        AbiValue::String("cred://s3/test".to_string()),
    );
    params
}

fn operation(name: &str) -> OperationMetadata {
    OperationMetadata {
        name: name.to_string(),
        display_name: name.to_string(),
        description: format!("{name} fixture operation"),
        parameter_schema: ParameterSchema {
            fields: Vec::new(),
            allow_extra: true,
        },
        input_schema: TableSchemaRef::Any,
        output_schema: TableSchemaRef::SameAsInput,
        capabilities: vec![ProviderCapability::PureTransformPlan],
        deterministic: true,
    }
}

fn manifest(provider: &str, operations: Vec<OperationMetadata>) -> PluginManifest {
    PluginManifest {
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        provider: ProviderMetadata {
            name: provider.to_string(),
            version: PROVIDER_VERSION.to_string(),
            display_name: provider.to_string(),
            description: "fixture provider".to_string(),
            adapter: ProviderAdapterKind::StaticNative,
            capabilities: vec![ProviderCapability::PureTransformPlan],
        },
        operations,
        source_endpoints: Vec::new(),
        sink_endpoints: Vec::new(),
        transform_endpoints: Vec::new(),
    }
}

fn endpoint(name: &str, mode: EndpointMode) -> EndpointMetadata {
    let capability = match mode {
        EndpointMode::Source => ProviderCapability::SourceRead,
        EndpointMode::Sink => ProviderCapability::SinkWrite,
        EndpointMode::Transform => ProviderCapability::TransformExecute,
    };
    EndpointMetadata {
        name: name.to_string(),
        mode,
        display_name: name.to_string(),
        description: format!("{name} fixture endpoint"),
        parameter_schema: ParameterSchema {
            fields: Vec::new(),
            allow_extra: true,
        },
        table_schema: TableSchemaRef::Any,
        capabilities: vec![capability],
        sink_declaration: match mode {
            EndpointMode::Source | EndpointMode::Transform => None,
            EndpointMode::Sink => Some(dry_run_plugin_sink_declaration()),
        },
    }
}

fn endpoint_manifest(
    provider: &str,
    source_endpoints: Vec<EndpointMetadata>,
    sink_endpoints: Vec<EndpointMetadata>,
) -> PluginManifest {
    PluginManifest {
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        provider: ProviderMetadata {
            name: provider.to_string(),
            version: PROVIDER_VERSION.to_string(),
            display_name: provider.to_string(),
            description: "endpoint fixture provider".to_string(),
            adapter: ProviderAdapterKind::StaticNative,
            capabilities: vec![
                ProviderCapability::SourceRead,
                ProviderCapability::SinkWrite,
            ],
        },
        operations: Vec::new(),
        source_endpoints,
        sink_endpoints,
        transform_endpoints: Vec::new(),
    }
}

fn registry() -> Result<AbiProviderRegistry, String> {
    let mut registry = AbiProviderRegistry::new();
    registry
        .register_manifest(manifest(PROVIDER_B, vec![operation(OP_REMOVE)]))
        .map_err(|error| error.to_string())?;
    registry
        .register_manifest(manifest(PROVIDER_A, vec![operation(OP_RENAME)]))
        .map_err(|error| error.to_string())?;
    Ok(registry)
}

fn rename_transform(params: HashMap<String, String>) -> Transformation {
    Transformation::new(OP_RENAME, COLUMN_FROM, "rename fixture")
        .with_params(params)
        .with_index(7)
}

fn rename_plan() -> TransformPlan {
    TransformPlan {
        steps: vec![TransformPlanStep {
            id: "rename-step".to_string(),
            op: TransformPlanOp::RenameColumn {
                from: COLUMN_FROM.to_string(),
                to: COLUMN_TO.to_string(),
            },
        }],
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    }
}

fn unsupported_plan() -> TransformPlan {
    TransformPlan {
        steps: vec![TransformPlanStep {
            id: "unsupported-step".to_string(),
            op: TransformPlanOp::FilterExpr {
                expression: "old > 1".to_string(),
            },
        }],
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    }
}

fn network_plan() -> TransformPlan {
    let mut plan = rename_plan();
    plan.required_capabilities = vec![
        ProviderCapability::PureTransformPlan,
        ProviderCapability::Network,
    ];
    plan
}

fn input_schema() -> TableSchema {
    TableSchema {
        fields: vec![FieldSchema {
            name: COLUMN_FROM.to_string(),
            data_type: AbiDataType::Int64,
            nullable: false,
        }],
    }
}

fn input_frame() -> Result<seaglass_dataframe_model::shared_df::SharedDataFrame, String> {
    let df = DataFrame::new(
        PIPELINE_TEST_ROWS,
        vec![Column::new(COLUMN_FROM.into(), &[1_i64, 2_i64])],
    )
    .map_err(|error| error.to_string())?;
    Ok(std::sync::Arc::new(df))
}

fn execution_identity() -> ProviderExecutionIdentity {
    ProviderExecutionIdentity {
        plugin_artifact_hash: Some(PLUGIN_ARTIFACT_HASH.to_string()),
        policy_fingerprint: Some(POLICY_FINGERPRINT.to_string()),
        runner_fingerprint: Some(RUNNER_FINGERPRINT.to_string()),
        runtime_budget_identity: Some(RUNTIME_BUDGET_IDENTITY.to_string()),
        adapter_fingerprint: Some(ADAPTER_FINGERPRINT.to_string()),
        input_schema_hash: Some(INPUT_SCHEMA_HASH.to_string()),
        input_data_hash: Some(INPUT_DATA_HASH.to_string()),
        output_schema_hash: Some(OUTPUT_SCHEMA_HASH.to_string()),
        output_data_hash: Some(OUTPUT_DATA_HASH.to_string()),
        credential_ref_hash: Some(redacted_reference_hash(SECRET_CREDENTIAL_REF)),
    }
}

#[test]
fn pipeline_transform_resolves_provider_without_mutating_pipeline_node_shape() -> Result<(), String>
{
    let mut params = HashMap::new();
    params.insert(PARAM_NEW_NAME.to_string(), COLUMN_TO.to_string());
    let transform = rename_transform(params);
    let registry = registry()?;

    let resolved = resolve_pipeline_transform(&RegistryView(&registry), NODE_ID, &transform)
        .ok_or_else(|| "rename operation should resolve through provider registry".to_string())?;

    assert_eq!(resolved.invocation.node_id, NODE_ID);
    assert_eq!(resolved.invocation.transformation_index, 7);
    assert_eq!(resolved.invocation.operation, OP_RENAME);
    assert_eq!(resolved.provider.provider.name, PROVIDER_A);
    assert_eq!(resolved.operation.name, OP_RENAME);
    assert_eq!(
        resolved.invocation.params.get(PIPELINE_COLUMN_PARAM),
        Some(&AbiValue::String(COLUMN_FROM.to_string()))
    );
    assert_eq!(
        resolved.invocation.params.get(PARAM_NEW_NAME),
        Some(&AbiValue::String(COLUMN_TO.to_string()))
    );

    let missing = Transformation::new("UnknownPluginOp", COLUMN_FROM, "unknown");
    assert!(resolve_pipeline_transform(&RegistryView(&registry), NODE_ID, &missing).is_none());
    Ok(())
}

#[test]
fn provider_resolution_derives_stable_cache_key_and_plan_receipt() -> Result<(), String> {
    let mut params = HashMap::new();
    params.insert(PARAM_NEW_NAME.to_string(), COLUMN_TO.to_string());
    let transform = rename_transform(params);
    let registry = registry()?;
    let resolved = resolve_pipeline_transform(&RegistryView(&registry), NODE_ID, &transform)
        .ok_or_else(|| "rename operation should resolve through provider registry".to_string())?;
    let plan = rename_plan();

    let cache_key = resolved.cache_key();
    let replay_cache_key = resolved.cache_key();
    assert_eq!(cache_key.len(), 64);
    assert_eq!(cache_key, replay_cache_key);

    let receipt = resolved.plan_receipt(&plan, CacheDecision::Stored);
    assert_eq!(receipt.provider, PROVIDER_A);
    assert_eq!(receipt.provider_version, PROVIDER_VERSION);
    assert_eq!(receipt.abi_version, PLUGIN_ABI_VERSION);
    assert_eq!(receipt.operation, OP_RENAME);
    assert_eq!(receipt.mode, ExecutionMode::PlanLowered);
    assert_eq!(receipt.cache_decision, CacheDecision::Stored);
    assert_eq!(receipt.cache_denial_reason, None);
    assert_eq!(
        receipt.product_kind,
        Some(ProductKind::DeclarativeTransformPlanProvider)
    );
    assert!(receipt
        .manifest_fingerprint
        .as_deref()
        .is_some_and(|hash| hash.starts_with("blake3:")));
    assert_eq!(
        receipt.status,
        seaglass_registry_model::ExecutionReceiptStatus::Succeeded
    );
    assert_eq!(receipt.params_hash.len(), 64);
    assert_eq!(receipt.plan_hash.as_ref().map(String::len), Some(64));
    assert!(requires_pure_transform_plan(&receipt));
    Ok(())
}

// r[verify pipeline-execution.bounded-phase-route-values.scenario.strict-gate]
#[test]
fn provider_transform_route_inline_size_stays_bounded() {
    let actual_bytes = std::mem::size_of::<ProviderTransformRoute>();

    assert!(
        actual_bytes <= MAX_INLINE_PROVIDER_ROUTE_BYTES,
        "ProviderTransformRoute uses {actual_bytes} inline bytes; maximum is {MAX_INLINE_PROVIDER_ROUTE_BYTES}"
    );
}

// r[verify pipeline-execution.bounded-phase-route-values.scenario.compatibility]
#[test]
fn explicit_provider_route_preserves_builtin_fallback_and_errors_unknown_route(
) -> Result<(), String> {
    let mut params = HashMap::new();
    params.insert(PARAM_NEW_NAME.to_string(), COLUMN_TO.to_string());
    let transform = rename_transform(params);
    let registry = registry()?;

    assert!(matches!(
        select_provider_transform_route(&RegistryView(&registry), NODE_ID, &transform, false)
            .map_err(|error| error.to_string())?,
        ProviderTransformRoute::BuiltIn
    ));

    let provider_route =
        select_provider_transform_route(&RegistryView(&registry), NODE_ID, &transform, true)
            .map_err(|error| error.to_string())?;
    assert!(matches!(
        provider_route,
        ProviderTransformRoute::Provider(_)
    ));

    let missing = Transformation::new("UnknownPluginOp", COLUMN_FROM, "unknown");
    let missing_route =
        select_provider_transform_route(&RegistryView(&registry), NODE_ID, &missing, true);
    assert!(missing_route.is_err());
    Ok(())
}

#[test]
fn provider_backed_transform_builds_requests_lowers_plan_and_emits_receipt() -> Result<(), String> {
    let mut params = HashMap::new();
    params.insert(PARAM_NEW_NAME.to_string(), COLUMN_TO.to_string());
    let transform = rename_transform(params);
    let registry = registry()?;
    let ProviderTransformRoute::Provider(resolved) =
        select_provider_transform_route(&RegistryView(&registry), NODE_ID, &transform, true)
            .map_err(|error| error.to_string())?
    else {
        return Err("provider route should be selected".to_string());
    };
    let planner = FakeTransformPlanner::accepting(rename_plan());
    let policy = ProviderTransformPolicy {
        host_policy: HostPluginPolicy::declarative_only(local_abi_limits()),
        backend: TransformPlanBackend::NativePolars,
        cache_decision: CacheDecision::Stored,
        identity: execution_identity(),
    };

    let execution =
        execute_provider_transform(&planner, *resolved, input_frame()?, input_schema(), policy)
            .map_err(|error| error.to_string())?;

    assert_eq!(planner.call_counts(), (1, 1));
    let validate_requests = planner.validate_requests();
    let plan_requests = planner.plan_requests();
    assert_eq!(validate_requests[0].provider, PROVIDER_A);
    assert_eq!(validate_requests[0].operation, OP_RENAME);
    assert_eq!(
        plan_requests[0].allowed_capabilities,
        vec![ProviderCapability::PureTransformPlan]
    );
    assert_eq!(execution.output.get_column_names(), vec![COLUMN_TO]);
    assert_eq!(execution.receipt.provider, PROVIDER_A);
    assert_eq!(execution.receipt.operation, OP_RENAME);
    assert_eq!(execution.receipt.mode, ExecutionMode::PlanLowered);
    assert_eq!(execution.receipt.cache_decision, CacheDecision::Stored);
    assert_eq!(
        execution.receipt.input_schema_hash.as_deref(),
        Some(INPUT_SCHEMA_HASH)
    );
    assert_eq!(
        execution.receipt.input_data_hash.as_deref(),
        Some(INPUT_DATA_HASH)
    );
    assert_eq!(
        execution.receipt.output_schema_hash.as_deref(),
        Some(OUTPUT_SCHEMA_HASH)
    );
    assert_eq!(
        execution.receipt.output_data_hash.as_deref(),
        Some(OUTPUT_DATA_HASH)
    );
    assert_eq!(
        execution.receipt.policy_fingerprint.as_deref(),
        Some(POLICY_FINGERPRINT)
    );
    assert_eq!(
        execution.receipt.runtime_budget_identity.as_deref(),
        Some(RUNTIME_BUDGET_IDENTITY)
    );
    assert_eq!(
        execution.receipt.adapter_fingerprint.as_deref(),
        Some(ADAPTER_FINGERPRINT)
    );
    assert!(execution
        .receipt
        .runner_hash
        .as_deref()
        .is_some_and(|hash| hash.starts_with("blake3:")));
    assert!(execution
        .receipt
        .credential_ref_hash
        .as_deref()
        .is_some_and(|hash| hash.starts_with("blake3:")));
    assert_eq!(execution.cache_key.len(), 64);
    assert_eq!(
        execution.receipt.plan_hash.as_ref().map(String::len),
        Some(64)
    );
    Ok(())
}

#[test]
fn provider_plan_cache_key_changes_with_identity_dimensions() -> Result<(), String> {
    let mut params = HashMap::new();
    params.insert(PARAM_NEW_NAME.to_string(), COLUMN_TO.to_string());
    let transform = rename_transform(params);
    let registry = registry()?;
    let resolved = resolve_pipeline_transform(&RegistryView(&registry), NODE_ID, &transform)
        .ok_or_else(|| "provider should resolve".to_string())?;
    let plan = rename_plan();
    let identity = execution_identity();
    let base = resolved.plan_cache_key(&plan, &identity, CacheDecision::Stored);

    let mut changed_artifact = identity.clone();
    changed_artifact.plugin_artifact_hash = Some("blake3:artifact-b".to_string());
    assert_ne!(
        base,
        resolved.plan_cache_key(&plan, &changed_artifact, CacheDecision::Stored)
    );

    let mut changed_policy = identity.clone();
    changed_policy.policy_fingerprint = Some("blake3:policy-b".to_string());
    assert_ne!(
        base,
        resolved.plan_cache_key(&plan, &changed_policy, CacheDecision::Stored)
    );

    let mut changed_runner = identity.clone();
    changed_runner.runner_fingerprint = Some("blake3:runner-b".to_string());
    assert_ne!(
        base,
        resolved.plan_cache_key(&plan, &changed_runner, CacheDecision::Stored)
    );

    let mut changed_runtime_budget = identity.clone();
    changed_runtime_budget.runtime_budget_identity =
        Some("plugin-runtime-budget-policy:blake3:budget-b".to_string());
    assert_ne!(
        base,
        resolved.plan_cache_key(&plan, &changed_runtime_budget, CacheDecision::Stored)
    );

    let mut changed_adapter = identity.clone();
    changed_adapter.adapter_fingerprint = Some("blake3:adapter-b".to_string());
    assert_ne!(
        base,
        resolved.plan_cache_key(&plan, &changed_adapter, CacheDecision::Stored)
    );

    let mut changed_input_schema = identity.clone();
    changed_input_schema.input_schema_hash = Some("blake3:input-schema-b".to_string());
    assert_ne!(
        base,
        resolved.plan_cache_key(&plan, &changed_input_schema, CacheDecision::Stored)
    );

    let mut changed_input_data = identity.clone();
    changed_input_data.input_data_hash = Some("blake3:input-data-b".to_string());
    assert_ne!(
        base,
        resolved.plan_cache_key(&plan, &changed_input_data, CacheDecision::Stored)
    );

    assert_ne!(
        base,
        resolved.plan_cache_key(&unsupported_plan(), &identity, CacheDecision::Stored)
    );
    assert_ne!(
        base,
        resolved.plan_cache_key(&plan, &identity, CacheDecision::Bypassed)
    );
    Ok(())
}

#[test]
fn provider_receipts_redact_sensitive_references() -> Result<(), String> {
    let mut params = HashMap::new();
    params.insert(PARAM_NEW_NAME.to_string(), COLUMN_TO.to_string());
    let transform = rename_transform(params);
    let registry = registry()?;
    let resolved = resolve_pipeline_transform(&RegistryView(&registry), NODE_ID, &transform)
        .ok_or_else(|| "provider should resolve".to_string())?;
    let receipt = resolved.plan_receipt_with_identity(
        &rename_plan(),
        CacheDecision::Stored,
        &execution_identity(),
    );
    let serialized = serde_json::to_string(&receipt).map_err(|error| error.to_string())?;

    assert!(!serialized.contains(SECRET_CREDENTIAL_REF));
    assert!(!serialized.contains("raw-secret-token"));
    assert!(serialized.contains("blake3:"));
    assert_ne!(
        redacted_reference_hash(SECRET_CREDENTIAL_REF),
        SECRET_CREDENTIAL_REF
    );
    Ok(())
}

#[test]
fn cache_eligibility_follows_capability_use() {
    let pure = cache_eligibility_for_capabilities(&[ProviderCapability::PureTransformPlan], false);
    assert_eq!(pure.decision, CacheDecision::Miss);
    assert_eq!(pure.denial_reason, None);

    for capability in [
        ProviderCapability::MaterializedRun,
        ProviderCapability::SourceRead,
        ProviderCapability::SinkWrite,
        ProviderCapability::Network,
        ProviderCapability::Clock,
        ProviderCapability::CredentialRef,
        ProviderCapability::CacheRead,
    ] {
        let eligibility = cache_eligibility_for_capabilities(&[capability], false);
        assert_eq!(eligibility.decision, CacheDecision::NotEligible);
        assert_eq!(
            eligibility.denial_reason,
            Some(CacheDenialReason::AuthorityBearingCapabilityRequiresExplicitPolicy)
        );
        assert_eq!(
            cache_decision_for_capabilities(&[capability], false),
            CacheDecision::NotEligible
        );
    }

    let cache_write = cache_eligibility_for_capabilities(&[ProviderCapability::CacheWrite], false);
    assert_eq!(cache_write.decision, CacheDecision::NotEligible);
    assert_eq!(
        cache_write.denial_reason,
        Some(CacheDenialReason::CacheMutationRequiresExplicitPolicy)
    );

    let empty = cache_eligibility_for_capabilities(&[], false);
    assert_eq!(empty.decision, CacheDecision::NotEligible);
    assert_eq!(
        empty.denial_reason,
        Some(CacheDenialReason::MissingCacheSafeCapability)
    );

    assert_eq!(
        cache_decision_for_capabilities(&[ProviderCapability::Network], true),
        CacheDecision::Miss
    );
}

#[test]
fn provider_backed_transform_failures_stop_before_backend_mutation() -> Result<(), String> {
    let mut params = HashMap::new();
    params.insert(PARAM_NEW_NAME.to_string(), COLUMN_TO.to_string());
    let transform = rename_transform(params);
    let registry = registry()?;
    let resolved = resolve_pipeline_transform(&RegistryView(&registry), NODE_ID, &transform)
        .ok_or_else(|| "provider should resolve".to_string())?;
    let policy = ProviderTransformPolicy {
        host_policy: HostPluginPolicy::declarative_only(local_abi_limits()),
        backend: TransformPlanBackend::NativePolars,
        cache_decision: CacheDecision::Stored,
        identity: ProviderExecutionIdentity::default(),
    };

    let rejecting = FakeTransformPlanner::rejecting(rename_plan());
    let validation_error = execute_provider_transform(
        &rejecting,
        resolved.clone(),
        input_frame()?,
        input_schema(),
        policy.clone(),
    );
    assert!(validation_error.is_err());
    assert_eq!(rejecting.call_counts(), (1, 0));

    let unsupported = FakeTransformPlanner::accepting(unsupported_plan());
    let unsupported_error = execute_provider_transform(
        &unsupported,
        resolved.clone(),
        input_frame()?,
        input_schema(),
        policy.clone(),
    );
    assert!(unsupported_error.is_err());
    assert_eq!(unsupported.call_counts(), (1, 1));

    let denied = FakeTransformPlanner::accepting(network_plan());
    let denied_error =
        execute_provider_transform(&denied, resolved, input_frame()?, input_schema(), policy);
    assert!(denied_error.is_err());
    assert_eq!(denied.call_counts(), (1, 1));
    Ok(())
}

#[test]
fn provider_route_not_selected_leaves_builtin_compatibility_path_authoritative(
) -> Result<(), String> {
    let mut params = HashMap::new();
    params.insert(PARAM_NEW_NAME.to_string(), COLUMN_TO.to_string());
    let transform = rename_transform(params);
    let registry = registry()?;
    let planner = FakeTransformPlanner::accepting(rename_plan());

    let route =
        select_provider_transform_route(&RegistryView(&registry), NODE_ID, &transform, false)
            .map_err(|error| error.to_string())?;

    assert!(matches!(route, ProviderTransformRoute::BuiltIn));
    assert_eq!(planner.call_counts(), (0, 0));
    Ok(())
}

#[test]
fn cache_key_changes_when_resolved_provider_version_changes() -> Result<(), String> {
    let mut params = HashMap::new();
    params.insert(PARAM_NEW_NAME.to_string(), COLUMN_TO.to_string());
    let transform = rename_transform(params);
    let first_registry = registry()?;
    let first = resolve_pipeline_transform(&RegistryView(&first_registry), NODE_ID, &transform)
        .ok_or_else(|| "first provider should resolve".to_string())?;

    let mut second_registry = AbiProviderRegistry::new();
    let mut second_manifest = manifest(PROVIDER_A, vec![operation(OP_RENAME)]);
    second_manifest.provider.version = "2.0.0".to_string();
    second_registry
        .register_manifest(second_manifest)
        .map_err(|error| error.to_string())?;
    let second = resolve_pipeline_transform(&RegistryView(&second_registry), NODE_ID, &transform)
        .ok_or_else(|| "second provider should resolve".to_string())?;

    assert_ne!(first.cache_key(), second.cache_key());
    Ok(())
}

#[test]
fn pipeline_source_sink_endpoints_resolve_and_emit_receipts() -> Result<(), String> {
    const SOURCE_ENDPOINT: &str = "fixture_parquet_read";
    const SINK_ENDPOINT: &str = "fixture_parquet_write";

    let mut registry = AbiProviderRegistry::new();
    registry
        .register_manifest(endpoint_manifest(
            PROVIDER_A,
            vec![endpoint(SOURCE_ENDPOINT, EndpointMode::Source)],
            vec![endpoint(SINK_ENDPOINT, EndpointMode::Sink)],
        ))
        .map_err(|error| error.to_string())?;

    let mut source_params = BTreeMap::new();
    source_params.insert(
        "path".to_string(),
        AbiValue::String("fixtures/input.parquet".to_string()),
    );
    let source_invocation = ProviderEndpointInvocation::new(PROVIDER_A, SOURCE_ENDPOINT, NODE_ID)
        .with_params(source_params);
    let sink_invocation = ProviderEndpointInvocation::new(PROVIDER_A, SINK_ENDPOINT, NODE_ID);

    let source = resolve_pipeline_source(&RegistryView(&registry), source_invocation)
        .ok_or_else(|| "source endpoint should resolve".to_string())?;
    let sink = resolve_pipeline_sink(&RegistryView(&registry), sink_invocation)
        .ok_or_else(|| "sink endpoint should resolve".to_string())?;
    let missing_mode = resolve_pipeline_sink(
        &RegistryView(&registry),
        ProviderEndpointInvocation::new(PROVIDER_A, SOURCE_ENDPOINT, NODE_ID),
    );

    assert_eq!(source.provider.provider.name, PROVIDER_A);
    assert_eq!(source.endpoint.mode, EndpointMode::Source);
    assert_eq!(sink.endpoint.mode, EndpointMode::Sink);
    assert_eq!(source.cache_key().len(), 64);
    assert_eq!(sink.cache_key().len(), 64);
    assert!(missing_mode.is_none());

    let source_receipt = source.source_receipt(CacheDecision::Stored);
    let sink_receipt = sink.sink_receipt(CacheDecision::Bypassed);
    assert_eq!(source_receipt.mode, ExecutionMode::SourceRead);
    assert_eq!(sink_receipt.mode, ExecutionMode::SinkWrite);
    assert_eq!(
        source_receipt.endpoint_ref.as_deref(),
        Some("fixture-provider-a/fixture_parquet_read")
    );
    assert_eq!(
        sink_receipt.endpoint_ref.as_deref(),
        Some("fixture-provider-a/fixture_parquet_write")
    );
    assert_eq!(
        source_receipt.capabilities_used,
        vec![ProviderCapability::SourceRead]
    );
    assert_eq!(
        sink_receipt.capabilities_used,
        vec![ProviderCapability::SinkWrite]
    );
    Ok(())
}

#[test]
fn pipeline_boundary_invokes_static_native_local_source_sink_provider() -> Result<(), String> {
    let root = local_provider_test_root("pipeline-boundary");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    let provider = LocalFileIoProvider::new(root.clone(), local_abi_limits(), local_capabilities());
    let manifest = provider.manifest();
    let provider_name = manifest.provider.name.clone();
    let source_endpoint = manifest
        .source_endpoints
        .first()
        .ok_or_else(|| "local provider should expose source endpoint".to_string())?
        .name
        .clone();
    let sink_endpoint = manifest
        .sink_endpoints
        .first()
        .ok_or_else(|| "local provider should expose sink endpoint".to_string())?
        .name
        .clone();
    let mut registry = AbiProviderRegistry::new();
    registry
        .register_manifest(manifest)
        .map_err(|error| error.to_string())?;

    let params = local_file_params("provider/out.arrow");
    let sink = resolve_pipeline_sink(
        &RegistryView(&registry),
        ProviderEndpointInvocation::new(&provider_name, &sink_endpoint, NODE_ID)
            .with_params(params.clone()),
    )
    .ok_or_else(|| "local sink endpoint should resolve".to_string())?;
    let source = resolve_pipeline_source(
        &RegistryView(&registry),
        ProviderEndpointInvocation::new(&provider_name, &source_endpoint, NODE_ID)
            .with_params(params.clone()),
    )
    .ok_or_else(|| "local source endpoint should resolve".to_string())?;

    let input = local_payload(b"arrow-bytes".to_vec());
    let policy = ProviderEndpointPolicy::new(local_abi_limits(), local_capabilities());
    let sink_response = dispatch_pipeline_sink(
        &LocalProviderDispatcher(&provider),
        PipelineSinkDispatch {
            sink: sink.clone(),
            policy: policy.clone(),
            input,
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(sink_response.receipt.mode, ExecutionMode::SinkWrite);
    assert_eq!(
        std::fs::read(root.join("provider/out.arrow")).map_err(|error| error.to_string())?,
        b"arrow-bytes".to_vec()
    );

    let source_response = dispatch_pipeline_source(
        &LocalProviderDispatcher(&provider),
        PipelineSourceDispatch {
            source: source.clone(),
            policy,
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(source_response.output.bytes, Some(b"arrow-bytes".to_vec()));
    assert_eq!(source_response.receipt.mode, ExecutionMode::SourceRead);
    assert_eq!(source.cache_key().len(), 64);
    assert_eq!(sink.cache_key().len(), 64);
    let _cleanup_after = std::fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn pipeline_boundary_dispatches_local_duckdb_source_and_sink_provider() -> Result<(), String> {
    let root = local_provider_test_root("duckdb-dispatch");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("db")).map_err(|error| error.to_string())?;
    let source_database = root.join("db/source.duckdb");
    let sink_database = root.join("db/sink.duckdb");
    let source_connection = duckdb::Connection::open(&source_database)
        .map_err(|error| format!("open source duckdb: {error}"))?;
    source_connection
        .execute("CREATE TABLE input AS SELECT 1 AS id, 'alpha' AS name", [])
        .map_err(|error| format!("seed source duckdb: {error}"))?;
    drop(source_connection);

    let provider =
        LocalDuckDbIoProvider::new(root.clone(), duckdb_abi_limits(), local_capabilities());
    let manifest = provider.manifest();
    let provider_name = manifest.provider.name.clone();
    let source_endpoint = manifest
        .source_endpoints
        .first()
        .ok_or_else(|| "duckdb provider should expose source endpoint".to_string())?
        .name
        .clone();
    let sink_endpoint = manifest
        .sink_endpoints
        .first()
        .ok_or_else(|| "duckdb provider should expose sink endpoint".to_string())?
        .name
        .clone();
    let mut registry = AbiProviderRegistry::new();
    registry
        .register_manifest(manifest)
        .map_err(|error| error.to_string())?;

    let source = resolve_pipeline_source(
        &RegistryView(&registry),
        ProviderEndpointInvocation::new(&provider_name, &source_endpoint, NODE_ID)
            .with_params(local_duckdb_params("db/source.duckdb", "input")),
    )
    .ok_or_else(|| "duckdb source endpoint should resolve".to_string())?;
    let policy = ProviderEndpointPolicy::new(duckdb_abi_limits(), local_capabilities());
    let source_response = dispatch_pipeline_source(
        &LocalDuckDbDispatcher(&provider),
        PipelineSourceDispatch {
            source: source.clone(),
            policy: policy.clone(),
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(source_response.output.format, DataPlaneFormat::Parquet);
    assert_eq!(source_response.output.row_count, Some(1));
    assert_eq!(source_response.receipt.mode, ExecutionMode::SourceRead);
    assert_eq!(
        source_response.receipt.capabilities_used,
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::FilesystemRead,
        ]
    );

    let sink = resolve_pipeline_sink(
        &RegistryView(&registry),
        ProviderEndpointInvocation::new(&provider_name, &sink_endpoint, NODE_ID).with_params(
            local_duckdb_sink_params("db/sink.duckdb", "copied", "overwrite"),
        ),
    )
    .ok_or_else(|| "duckdb sink endpoint should resolve".to_string())?;
    let sink_response = dispatch_pipeline_sink(
        &LocalDuckDbDispatcher(&provider),
        PipelineSinkDispatch {
            sink: sink.clone(),
            policy,
            input: source_response.output,
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(sink_response.receipt.mode, ExecutionMode::SinkWrite);
    assert_eq!(
        sink_response.receipt.capabilities_used,
        vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemWrite,
        ]
    );

    let sink_connection = duckdb::Connection::open(&sink_database)
        .map_err(|error| format!("open sink duckdb: {error}"))?;
    let copied_count: i64 = sink_connection
        .query_row("SELECT COUNT(*) FROM copied", [], |row| row.get(0))
        .map_err(|error| format!("query sink duckdb: {error}"))?;
    assert_eq!(copied_count, 1);
    assert_eq!(source.cache_key().len(), 64);
    assert_eq!(sink.cache_key().len(), 64);
    let _cleanup_after = std::fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn pipeline_boundary_dispatches_local_sqlite_source_and_sink_provider() -> Result<(), String> {
    let root = local_provider_test_root("sqlite-dispatch");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("db")).map_err(|error| error.to_string())?;
    let source_connection = rusqlite::Connection::open(root.join("db/source.sqlite"))
        .map_err(|error| format!("open source sqlite: {error}"))?;
    source_connection
        .execute_batch(
            "CREATE TABLE input (id INTEGER, name TEXT); INSERT INTO input VALUES (1, 'alpha');",
        )
        .map_err(|error| format!("seed source sqlite: {error}"))?;
    drop(source_connection);

    let provider =
        LocalSqliteIoProvider::new(root.clone(), duckdb_abi_limits(), local_capabilities());
    let manifest = provider.manifest();
    let provider_name = manifest.provider.name.clone();
    let source_endpoint = manifest
        .source_endpoints
        .first()
        .ok_or_else(|| "sqlite provider should expose source endpoint".to_string())?
        .name
        .clone();
    let sink_endpoint = manifest
        .sink_endpoints
        .first()
        .ok_or_else(|| "sqlite provider should expose sink endpoint".to_string())?
        .name
        .clone();
    let mut registry = AbiProviderRegistry::new();
    registry
        .register_manifest(manifest)
        .map_err(|error| error.to_string())?;

    let source = resolve_pipeline_source(
        &RegistryView(&registry),
        ProviderEndpointInvocation::new(&provider_name, &source_endpoint, NODE_ID)
            .with_params(local_duckdb_params("db/source.sqlite", "input")),
    )
    .ok_or_else(|| "sqlite source endpoint should resolve".to_string())?;
    let policy = ProviderEndpointPolicy::new(duckdb_abi_limits(), local_capabilities());
    let source_response = dispatch_pipeline_source(
        &LocalSqliteDispatcher(&provider),
        PipelineSourceDispatch {
            source,
            policy: policy.clone(),
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(source_response.output.format, DataPlaneFormat::Parquet);
    assert_eq!(source_response.output.row_count, Some(1));
    assert_eq!(source_response.receipt.mode, ExecutionMode::SourceRead);

    let sink = resolve_pipeline_sink(
        &RegistryView(&registry),
        ProviderEndpointInvocation::new(&provider_name, &sink_endpoint, NODE_ID).with_params(
            local_duckdb_sink_params("db/sink.sqlite", "copied", "create_new"),
        ),
    )
    .ok_or_else(|| "sqlite sink endpoint should resolve".to_string())?;
    let sink_response = dispatch_pipeline_sink(
        &LocalSqliteDispatcher(&provider),
        PipelineSinkDispatch {
            sink,
            policy,
            input: source_response.output,
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(sink_response.receipt.mode, ExecutionMode::SinkWrite);

    let sink_connection = rusqlite::Connection::open(root.join("db/sink.sqlite"))
        .map_err(|error| format!("open sink sqlite: {error}"))?;
    let copied: String = sink_connection
        .query_row("SELECT name FROM copied WHERE id = 1", [], |row| row.get(0))
        .map_err(|error| format!("query sink sqlite: {error}"))?;
    assert_eq!(copied, "alpha");
    let _cleanup_after = std::fs::remove_dir_all(&root);
    Ok(())
}

#[test]
fn pipeline_dispatch_fails_closed_when_capability_policy_denies_source_or_sink(
) -> Result<(), String> {
    let root = local_provider_test_root("dispatch-denied");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("provider")).map_err(|error| error.to_string())?;
    std::fs::write(root.join("provider/in.arrow"), b"arrow-bytes")
        .map_err(|error| error.to_string())?;
    let provider = LocalFileIoProvider::new(root.clone(), local_abi_limits(), local_capabilities());
    let manifest = provider.manifest();
    let provider_name = manifest.provider.name.clone();
    let source_endpoint = manifest
        .source_endpoints
        .first()
        .ok_or_else(|| "local provider should expose source endpoint".to_string())?
        .name
        .clone();
    let sink_endpoint = manifest
        .sink_endpoints
        .first()
        .ok_or_else(|| "local provider should expose sink endpoint".to_string())?
        .name
        .clone();
    let mut registry = AbiProviderRegistry::new();
    registry
        .register_manifest(manifest)
        .map_err(|error| error.to_string())?;

    let source = resolve_pipeline_source(
        &RegistryView(&registry),
        ProviderEndpointInvocation::new(&provider_name, &source_endpoint, NODE_ID)
            .with_params(local_file_params("provider/in.arrow")),
    )
    .ok_or_else(|| "local source endpoint should resolve".to_string())?;
    let source_error = dispatch_pipeline_source(
        &LocalProviderDispatcher(&provider),
        PipelineSourceDispatch {
            source,
            policy: ProviderEndpointPolicy::new(
                local_abi_limits(),
                vec![ProviderCapability::SourceRead],
            ),
        },
    )
    .expect_err("missing filesystem-read should deny source dispatch");
    assert!(source_error.to_string().contains("FilesystemRead"));

    let sink = resolve_pipeline_sink(
        &RegistryView(&registry),
        ProviderEndpointInvocation::new(&provider_name, &sink_endpoint, NODE_ID)
            .with_params(local_file_params("provider/denied.arrow")),
    )
    .ok_or_else(|| "local sink endpoint should resolve".to_string())?;
    let sink_error = dispatch_pipeline_sink(
        &LocalProviderDispatcher(&provider),
        PipelineSinkDispatch {
            sink,
            policy: ProviderEndpointPolicy::new(
                local_abi_limits(),
                vec![ProviderCapability::SinkWrite],
            ),
            input: local_payload(b"denied".to_vec()),
        },
    )
    .expect_err("missing filesystem-write should deny sink dispatch");
    assert!(sink_error.to_string().contains("FilesystemWrite"));
    assert!(!root.join("provider/denied.arrow").exists());
    let _cleanup_after = std::fs::remove_dir_all(&root);
    Ok(())
}

fn local_provider_test_root(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "seaglass-provider-boundary-{name}-{}",
        std::process::id()
    ))
}

fn local_capabilities() -> Vec<ProviderCapability> {
    vec![
        ProviderCapability::SourceRead,
        ProviderCapability::SinkWrite,
        ProviderCapability::FilesystemRead,
        ProviderCapability::FilesystemWrite,
    ]
}

fn local_abi_limits() -> AbiLimits {
    AbiLimits {
        max_name_bytes: 64,
        max_parameters: 8,
        max_plan_depth: 4,
        max_plan_steps: 8,
        max_payload_bytes: 64,
        max_rows: 4,
        max_endpoint_bytes: 64,
    }
}

fn duckdb_abi_limits() -> AbiLimits {
    AbiLimits {
        max_payload_bytes: 1_048_576,
        ..local_abi_limits()
    }
}

fn local_duckdb_params(path: &str, table: &str) -> BTreeMap<String, AbiValue> {
    let mut params = BTreeMap::new();
    let previous_path = params.insert(
        "database_path".to_string(),
        AbiValue::String(path.to_string()),
    );
    let previous_table = params.insert("table".to_string(), AbiValue::String(table.to_string()));
    let previous_format = params.insert(
        "format".to_string(),
        AbiValue::String("parquet".to_string()),
    );
    assert!(previous_path.is_none());
    assert!(previous_table.is_none());
    assert!(previous_format.is_none());
    params
}

fn local_duckdb_sink_params(
    path: &str,
    table: &str,
    write_mode: &str,
) -> BTreeMap<String, AbiValue> {
    let mut params = local_duckdb_params(path, table);
    let previous_mode = params.insert(
        "write_mode".to_string(),
        AbiValue::String(write_mode.to_string()),
    );
    assert!(previous_mode.is_none());
    params
}

fn local_file_params(path: &str) -> BTreeMap<String, AbiValue> {
    let mut params = BTreeMap::new();
    let previous_path = params.insert("path".to_string(), AbiValue::String(path.to_string()));
    let previous_format = params.insert(
        "format".to_string(),
        AbiValue::String("arrow_ipc".to_string()),
    );
    assert!(previous_path.is_none());
    assert!(previous_format.is_none());
    params
}

fn local_payload(bytes: Vec<u8>) -> DataPlanePayload {
    // The local-file provider verifies the declared hash against the inline
    // bytes, so the fixture must carry the real digest.
    let data_hash = blake3::hash(&bytes).to_hex().to_string();
    DataPlanePayload {
        format: DataPlaneFormat::ArrowIpc,
        byte_count: bytes.len() as u64,
        bytes: Some(bytes),
        artifact_ref: None,
        row_count: Some(1),
        schema_hash: "schema-hash".to_string(),
        data_hash,
    }
}

fn pipeline_postgres_row_schema() -> TableSchema {
    TableSchema {
        fields: vec![
            FieldSchema {
                name: "id".to_string(),
                data_type: AbiDataType::Int64,
                nullable: false,
            },
            FieldSchema {
                name: "email".to_string(),
                data_type: AbiDataType::Utf8,
                nullable: true,
            },
        ],
    }
}

fn pipeline_postgres_schema_hash(schema: &TableSchema) -> String {
    let schema_json = serde_json::to_string(schema).expect("pipeline postgres schema serializes");
    blake3::hash(schema_json.as_bytes()).to_hex()[..16].to_string()
}

fn pipeline_postgres_row_payload() -> DataPlanePayload {
    let schema = pipeline_postgres_row_schema();
    let mut row = BTreeMap::new();
    row.insert("id".to_string(), AbiValue::I64(1));
    row.insert(
        "email".to_string(),
        AbiValue::String("pipeline@example.invalid".to_string()),
    );
    let envelope = serde_json::json!({
        "schema": schema,
        "rows": [row],
    });
    let bytes = serde_json::to_vec(&envelope).expect("pipeline postgres rows serialize");
    DataPlanePayload {
        format: DataPlaneFormat::ArrowIpc,
        byte_count: bytes.len() as u64,
        bytes: Some(bytes.clone()),
        artifact_ref: Some("local://pipeline-postgres-rowset".to_string()),
        row_count: Some(1),
        schema_hash: pipeline_postgres_schema_hash(&pipeline_postgres_row_schema()),
        data_hash: blake3::hash(&bytes).to_hex().to_string(),
    }
}

#[test]
fn pipeline_boundary_dispatches_s3_object_store_source_and_sink_provider() -> Result<(), String> {
    let client = PipelineS3Client::default();
    client.insert(
        "https://minio.local",
        "approved-bucket",
        "datasets/input.parquet",
        b"input-parquet".to_vec(),
    );
    client.insert(
        "https://minio.local",
        "approved-bucket",
        "datasets/next.parquet",
        pipeline_s3_parquet_object(&[7, 8]),
    );
    let provider = S3ObjectStoreIoProvider::new(
        client,
        S3ConnectorPolicy::new(
            vec!["https://minio.local".to_string()],
            vec!["us-test-1".to_string()],
            vec!["approved-bucket".to_string()],
            vec!["datasets/".to_string()],
            vec!["cred://s3/test".to_string()],
        ),
        AbiLimits {
            max_payload_bytes: 1024,
            ..local_abi_limits()
        },
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
    );
    let mut registry = AbiProviderRegistry::new();
    registry
        .register_manifest(provider.manifest())
        .map_err(|error| error.to_string())?;
    let view = RegistryView(&registry);
    let source = resolve_pipeline_source(
        &view,
        ProviderEndpointInvocation::new("s3-object-store", "read_s3_object", NODE_ID)
            .with_params(pipeline_s3_params("datasets/input.parquet", None)),
    )
    .ok_or_else(|| "S3 source should resolve".to_string())?;
    let source_response = dispatch_pipeline_source(
        &PipelineS3Dispatcher(&provider),
        PipelineSourceDispatch {
            source,
            policy: ProviderEndpointPolicy::new(
                postgres_abi_limits(),
                vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
            ),
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(
        source_response.output.bytes,
        Some(b"input-parquet".to_vec())
    );
    assert_eq!(source_response.receipt.mode, ExecutionMode::SourceRead);
    assert!(source_response.receipt.credential_ref_hash.is_some());

    let inventory_source = resolve_pipeline_source(
        &view,
        ProviderEndpointInvocation::new("s3-object-store", "list_s3_prefix_inventory", NODE_ID)
            .with_params(pipeline_s3_inventory_params("datasets/", 10)),
    )
    .ok_or_else(|| "S3 inventory source should resolve".to_string())?;
    let inventory_response = dispatch_pipeline_source(
        &PipelineS3Dispatcher(&provider),
        PipelineSourceDispatch {
            source: inventory_source,
            policy: ProviderEndpointPolicy::new(
                AbiLimits {
                    max_payload_bytes: 4096,
                    max_rows: 32,
                    ..local_abi_limits()
                },
                vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
            ),
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(inventory_response.receipt.mode, ExecutionMode::SourceRead);
    assert_eq!(inventory_response.output.row_count, Some(2));
    let inventory_receipt =
        serde_json::to_string(&inventory_response.receipt).map_err(|error| error.to_string())?;
    assert!(!inventory_receipt.contains("datasets/"));
    assert!(!inventory_receipt.contains("cred://s3/test"));

    let incremental_source = resolve_pipeline_source(
        &view,
        ProviderEndpointInvocation::new("s3-object-store", "read_s3_incremental_objects", NODE_ID)
            .with_params(pipeline_s3_incremental_params("datasets/", 10)),
    )
    .ok_or_else(|| "S3 incremental source should resolve".to_string())?;
    let incremental_response = dispatch_pipeline_source(
        &PipelineS3Dispatcher(&provider),
        PipelineSourceDispatch {
            source: incremental_source,
            policy: ProviderEndpointPolicy::new(
                AbiLimits {
                    max_payload_bytes: 4096,
                    max_rows: 32,
                    ..local_abi_limits()
                },
                vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
            ),
        },
    )
    .map_err(|error| error.to_string())?;
    let incremental_bytes = incremental_response
        .output
        .bytes
        .as_deref()
        .ok_or_else(|| "S3 incremental read should return inline bytes".to_string())?;
    let incremental_table = {
        use polars::prelude::SerReader;
        polars::prelude::ParquetReader::new(std::io::Cursor::new(incremental_bytes))
            .finish()
            .map_err(|error| error.to_string())?
    };
    assert_eq!(incremental_response.output.row_count, Some(2));
    assert_eq!(incremental_table.height(), 2);
    let incremental_receipt =
        serde_json::to_string(&incremental_response.receipt).map_err(|error| error.to_string())?;
    assert!(incremental_receipt.contains("s3-object-store-incremental"));
    assert!(incremental_receipt.contains("bookmark_ref_hash="));
    assert!(!incremental_receipt.contains("s3-bookmark:pipeline"));
    assert!(!incremental_receipt.contains("datasets/next.parquet"));
    assert!(!incremental_receipt.contains("cred://s3/test"));

    let sink = resolve_pipeline_sink(
        &view,
        ProviderEndpointInvocation::new("s3-object-store", "write_s3_object", NODE_ID).with_params(
            pipeline_s3_params("datasets/output.parquet", Some("create_new")),
        ),
    )
    .ok_or_else(|| "S3 sink should resolve".to_string())?;
    let sink_response = dispatch_pipeline_sink(
        &PipelineS3Dispatcher(&provider),
        PipelineSinkDispatch {
            sink,
            policy: ProviderEndpointPolicy::new(
                AbiLimits {
                    max_payload_bytes: 1024,
                    ..local_abi_limits()
                },
                vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
            ),
            input: DataPlanePayload {
                format: DataPlaneFormat::Parquet,
                byte_count: 12,
                bytes: Some(b"sink-parquet".to_vec()),
                artifact_ref: Some("pipeline-sink.parquet".to_string()),
                row_count: Some(1),
                schema_hash: "schema-hash".to_string(),
                data_hash: "data-hash".to_string(),
            },
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(sink_response.receipt.mode, ExecutionMode::SinkWrite);
    assert!(sink_response.receipt.idempotency_key.is_some());
    let receipt =
        serde_json::to_string(&sink_response.receipt).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("cred://s3/test"));
    assert!(!receipt.contains("pipeline-idem"));
    Ok(())
}

#[test]
fn pipeline_boundary_dispatches_postgres_source_and_sink_provider() -> Result<(), String> {
    let provider = pipeline_postgres_provider();
    let mut registry = AbiProviderRegistry::new();
    registry
        .register_manifest(provider.manifest())
        .map_err(|error| error.to_string())?;
    let view = RegistryView(&registry);
    let source = resolve_pipeline_source(
        &view,
        ProviderEndpointInvocation::new("postgres-database", "read_postgres", NODE_ID)
            .with_params(pipeline_postgres_params("people", false)),
    )
    .ok_or_else(|| "Postgres source should resolve".to_string())?;
    let source_response = dispatch_pipeline_source(
        &PipelinePostgresDispatcher(&provider),
        PipelineSourceDispatch {
            source,
            policy: ProviderEndpointPolicy::new(
                postgres_abi_limits(),
                vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
            ),
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(
        source_response.output.bytes,
        Some(b"postgres-pipeline".to_vec())
    );
    assert_eq!(source_response.receipt.mode, ExecutionMode::SourceRead);
    assert!(source_response.receipt.credential_ref_hash.is_some());

    let cursor_source = resolve_pipeline_source(
        &view,
        ProviderEndpointInvocation::new("postgres-database", "read_postgres", NODE_ID)
            .with_params(pipeline_postgres_cursor_params("people")),
    )
    .ok_or_else(|| "Postgres cursor source should resolve".to_string())?;
    let cursor_response = dispatch_pipeline_source(
        &PipelinePostgresDispatcher(&provider),
        PipelineSourceDispatch {
            source: cursor_source,
            policy: ProviderEndpointPolicy::new(
                postgres_abi_limits(),
                vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
            ),
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(cursor_response.receipt.mode, ExecutionMode::SourceRead);
    assert!(cursor_response.receipt.transaction_ref.is_some());
    let cursor_receipt =
        serde_json::to_string(&cursor_response.receipt).map_err(|error| error.to_string())?;
    assert!(cursor_receipt.contains("cursor_window"));
    assert!(cursor_receipt.contains("page_size=50"));
    assert!(!cursor_receipt.contains("updated_at"));
    assert!(!cursor_receipt.contains("2026-05-12T00:00:00Z"));

    let sink = resolve_pipeline_sink(
        &view,
        ProviderEndpointInvocation::new("postgres-database", "write_postgres", NODE_ID)
            .with_params(pipeline_postgres_params("people", true)),
    )
    .ok_or_else(|| "Postgres sink should resolve".to_string())?;
    let sink_response = dispatch_pipeline_sink(
        &PipelinePostgresDispatcher(&provider),
        PipelineSinkDispatch {
            sink,
            policy: ProviderEndpointPolicy::new(
                postgres_abi_limits(),
                vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                    ProviderCapability::TransactionalWrite,
                ],
            ),
            input: pipeline_postgres_row_payload(),
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(sink_response.receipt.mode, ExecutionMode::SinkWrite);
    assert!(sink_response.receipt.transaction_ref.is_some());
    let receipt =
        serde_json::to_string(&sink_response.receipt).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("cred://postgres/analytics"));
    assert!(!receipt.contains("warehouse.internal"));
    assert!(!receipt.contains("pg-pipeline-idem"));

    let upsert_sink = resolve_pipeline_sink(
        &view,
        ProviderEndpointInvocation::new("postgres-database", "write_postgres", NODE_ID)
            .with_params(pipeline_postgres_upsert_params("people")),
    )
    .ok_or_else(|| "Postgres upsert sink should resolve".to_string())?;
    let upsert_response = dispatch_pipeline_sink(
        &PipelinePostgresDispatcher(&provider),
        PipelineSinkDispatch {
            sink: upsert_sink,
            policy: ProviderEndpointPolicy::new(
                postgres_abi_limits(),
                vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                    ProviderCapability::TransactionalWrite,
                ],
            ),
            input: pipeline_postgres_row_payload(),
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(upsert_response.receipt.mode, ExecutionMode::SinkWrite);
    let upsert_receipt =
        serde_json::to_string(&upsert_response.receipt).map_err(|error| error.to_string())?;
    assert!(upsert_receipt.contains("conflict_action=update_columns"));
    assert!(!upsert_receipt.contains("people:id"));
    assert!(!upsert_receipt.contains("email"));
    assert!(!upsert_receipt.contains("pg-pipeline-idem"));
    Ok(())
}

#[test]
fn pipeline_boundary_dispatches_http_webhook_source_and_sink_provider() -> Result<(), String> {
    let provider = pipeline_http_webhook_provider();
    let mut registry = AbiProviderRegistry::new();
    registry
        .register_manifest(provider.manifest())
        .map_err(|error| error.to_string())?;
    let view = RegistryView(&registry);
    let source = resolve_pipeline_source(
        &view,
        ProviderEndpointInvocation::new("http-webhook", "read_http_template", NODE_ID).with_params(
            pipeline_http_webhook_params("customers-export", "internal-api", "GET", false),
        ),
    )
    .ok_or_else(|| "HTTP source should resolve".to_string())?;
    let source_response = dispatch_pipeline_source(
        &PipelineHttpWebhookDispatcher(&provider),
        PipelineSourceDispatch {
            source,
            policy: ProviderEndpointPolicy::new(
                http_webhook_abi_limits(),
                vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
            ),
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(
        source_response.output.bytes,
        Some(br#"[{"id":1,"name":"Ada"},{"id":2,"name":"Grace"}]"#.to_vec())
    );
    assert_eq!(source_response.receipt.mode, ExecutionMode::SourceRead);
    assert!(source_response.receipt.credential_ref_hash.is_some());
    let mut page_params =
        pipeline_http_webhook_params("customers-export", "internal-api", "GET", false);
    page_params.insert(
        "pagination_mode".to_string(),
        AbiValue::String("page_token".to_string()),
    );
    page_params.insert(
        "page_handle".to_string(),
        AbiValue::String("page-handle:customers:2".to_string()),
    );
    let page_source = resolve_pipeline_source(
        &view,
        ProviderEndpointInvocation::new("http-webhook", "read_http_template", NODE_ID)
            .with_params(page_params),
    )
    .ok_or_else(|| "HTTP paginated source should resolve".to_string())?;
    let page_response = dispatch_pipeline_source(
        &PipelineHttpWebhookDispatcher(&provider),
        PipelineSourceDispatch {
            source: page_source,
            policy: ProviderEndpointPolicy::new(
                http_webhook_abi_limits(),
                vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
            ),
        },
    )
    .map_err(|error| error.to_string())?;
    let page_receipt =
        serde_json::to_string(&page_response.receipt).map_err(|error| error.to_string())?;
    assert!(page_receipt.contains("response_contract_hash="));
    assert!(page_receipt.contains("page_handle_hash="));
    assert!(!page_receipt.contains("page-handle:customers:2"));
    assert!(!page_receipt.contains("customers-contract-v1"));

    let sink = resolve_pipeline_sink(
        &view,
        ProviderEndpointInvocation::new("http-webhook", "deliver_webhook_template", NODE_ID)
            .with_params(pipeline_http_webhook_params(
                "alerts-webhook",
                "ops-webhook",
                "POST",
                true,
            )),
    )
    .ok_or_else(|| "webhook sink should resolve".to_string())?;
    let sink_response = dispatch_pipeline_sink(
        &PipelineHttpWebhookDispatcher(&provider),
        PipelineSinkDispatch {
            sink,
            policy: ProviderEndpointPolicy::new(
                http_webhook_abi_limits(),
                vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
            ),
            input: local_payload(b"http-sink".to_vec()),
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(sink_response.receipt.mode, ExecutionMode::SinkWrite);
    assert!(sink_response.receipt.idempotency_key.is_some());
    let receipt =
        serde_json::to_string(&sink_response.receipt).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("cred://http/internal-api"));
    assert!(!receipt.contains("http-pipeline-idem"));
    assert!(!receipt.contains("internal-api"));
    assert!(!receipt.contains("ops-webhook"));
    Ok(())
}

#[derive(Debug, Default)]
struct MysqlBoundaryClient;

impl seaglass_connector_mysql::MysqlClient for MysqlBoundaryClient {
    fn describe_table(
        &self,
        _target: &seaglass_connector_mysql::MysqlRequestTarget<'_>,
        table: &str,
    ) -> seaglass_transform_registry::RegistryResult<
        Option<seaglass_connector_mysql::MysqlTableFacts>,
    > {
        Ok(Some(seaglass_connector_mysql::MysqlTableFacts {
            name: table.to_string(),
            engine: "InnoDB".to_string(),
            columns: vec!["id".to_string(), "name".to_string()],
            primary_key: vec!["id".to_string()],
        }))
    }

    fn read(
        &self,
        _target: &seaglass_connector_mysql::MysqlRequestTarget<'_>,
        _statement: &seaglass_connector_mysql::MysqlReadStatement,
    ) -> seaglass_transform_registry::RegistryResult<seaglass_connector_mysql::MysqlResultSet> {
        use seaglass_connector_mysql::{
            MysqlCell, MysqlColumnMeta, MysqlColumnType, MysqlResultSet,
        };
        Ok(MysqlResultSet {
            columns: vec![
                MysqlColumnMeta {
                    name: "id".to_string(),
                    column_type: MysqlColumnType::Int,
                    is_unsigned: false,
                    is_binary: false,
                },
                MysqlColumnMeta {
                    name: "name".to_string(),
                    column_type: MysqlColumnType::String,
                    is_unsigned: false,
                    is_binary: false,
                },
            ],
            rows: vec![vec![MysqlCell::Int(1), MysqlCell::Bytes(b"alpha".to_vec())]],
        })
    }

    fn write(
        &self,
        _target: &seaglass_connector_mysql::MysqlRequestTarget<'_>,
        plan: seaglass_connector_mysql::MysqlWritePlan,
    ) -> seaglass_transform_registry::RegistryResult<u64> {
        u64::try_from(plan.rows.len()).map_err(|error| {
            seaglass_transform_registry::TransformRegistryError::LocalEndpointFailed {
                function: "mysql boundary test".to_string(),
                reason: error.to_string(),
            }
        })
    }
}

struct MysqlBoundaryDispatcher<'a>(
    &'a seaglass_connector_mysql::MysqlIoProvider<MysqlBoundaryClient>,
);

impl ProviderEndpointDispatcher for MysqlBoundaryDispatcher<'_> {
    fn source(
        &self,
        request: SourceRequest,
    ) -> Result<seaglass_registry_model::SourceResponse, ProviderDispatchError> {
        self.0
            .source(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn sink(
        &self,
        request: SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, ProviderDispatchError> {
        self.0
            .sink(&request)
            .map_err(ProviderDispatchError::provider)
    }

    fn transform(
        &self,
        _request: seaglass_registry_model::TransformRequest,
    ) -> Result<seaglass_registry_model::TransformResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("transform unsupported"))
    }
}

fn mysql_boundary_capabilities() -> Vec<ProviderCapability> {
    vec![
        ProviderCapability::SourceRead,
        ProviderCapability::SinkWrite,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
        ProviderCapability::TransactionalWrite,
    ]
}

fn mysql_boundary_params(table: &str) -> BTreeMap<String, AbiValue> {
    [
        ("endpoint_url", "mysql://warehouse.internal:3306"),
        ("database", "analytics"),
        ("table", table),
        ("credential_ref", "cred://mysql/analytics"),
        ("tls_mode", "require"),
        ("format", "parquet"),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), AbiValue::String(value.to_string())))
    .collect()
}

#[test]
fn pipeline_boundary_dispatches_mysql_source_and_sink_provider() -> Result<(), String> {
    let policy = seaglass_connector_mysql::MysqlConnectorPolicy {
        allowed_endpoints: vec!["mysql://warehouse.internal:3306".to_string()],
        allowed_databases: vec!["analytics".to_string()],
        allowed_tables: vec!["people".to_string()],
        allowed_query_hashes: Vec::new(),
        allowed_credential_refs: vec!["cred://mysql/analytics".to_string()],
        allowed_tls_modes: vec!["require".to_string()],
        allowed_write_modes: vec!["append".to_string()],
    };
    let provider = seaglass_connector_mysql::MysqlIoProvider::new(
        MysqlBoundaryClient,
        policy,
        duckdb_abi_limits(),
        mysql_boundary_capabilities(),
    );
    let manifest = provider.manifest();
    let provider_name = manifest.provider.name.clone();
    let source_endpoint = manifest
        .source_endpoints
        .first()
        .ok_or_else(|| "mysql provider should expose source endpoint".to_string())?
        .name
        .clone();
    let sink_endpoint = manifest
        .sink_endpoints
        .first()
        .ok_or_else(|| "mysql provider should expose sink endpoint".to_string())?
        .name
        .clone();
    let mut registry = AbiProviderRegistry::new();
    registry
        .register_manifest(manifest)
        .map_err(|error| error.to_string())?;

    let source = resolve_pipeline_source(
        &RegistryView(&registry),
        ProviderEndpointInvocation::new(&provider_name, &source_endpoint, NODE_ID)
            .with_params(mysql_boundary_params("people")),
    )
    .ok_or_else(|| "mysql source endpoint should resolve".to_string())?;
    let policy = ProviderEndpointPolicy::new(duckdb_abi_limits(), mysql_boundary_capabilities());
    let source_response = dispatch_pipeline_source(
        &MysqlBoundaryDispatcher(&provider),
        PipelineSourceDispatch {
            source,
            policy: policy.clone(),
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(source_response.output.format, DataPlaneFormat::Parquet);
    assert_eq!(source_response.output.row_count, Some(1));
    assert_eq!(source_response.receipt.mode, ExecutionMode::SourceRead);

    let mut sink_params = mysql_boundary_params("people");
    let previous = sink_params.insert(
        "write_mode".to_string(),
        AbiValue::String("append".to_string()),
    );
    assert!(previous.is_none());
    let sink = resolve_pipeline_sink(
        &RegistryView(&registry),
        ProviderEndpointInvocation::new(&provider_name, &sink_endpoint, NODE_ID)
            .with_params(sink_params),
    )
    .ok_or_else(|| "mysql sink endpoint should resolve".to_string())?;
    let sink_response = dispatch_pipeline_sink(
        &MysqlBoundaryDispatcher(&provider),
        PipelineSinkDispatch {
            sink,
            policy,
            input: source_response.output,
        },
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(sink_response.receipt.mode, ExecutionMode::SinkWrite);
    Ok(())
}
