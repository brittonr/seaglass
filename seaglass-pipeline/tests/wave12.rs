use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use chrono::TimeZone;
use polars::df;
use polars::prelude::{DataFrame, IpcWriter, SerWriter};
use seaglass_kernel::pipeline::config::{ProviderEndpointRequest, ProviderEndpointSpec};
use seaglass_kernel::pipeline::{InputEndpoint, IoConfig};
use seaglass_pipeline::executor::{execute_pipeline_with_options, ExecutionOptions};
use seaglass_pipeline::provider_execution::{
    dataframe_to_table_schema, plan_sink, read_source_with_projection, write_sink_chunked,
};
use seaglass_pipeline::{Node, Pipeline, Transformation};
use seaglass_registry_model::{
    process_port_blake3_hex, stream_rolling_blake3_step, AbiDataType, AbiLimits, AbiValue,
    CacheDecision, DataPlaneFormat, DataPlanePayload, EndpointMetadata, EndpointMode,
    ExecutionMode, ExecutionReceipt, ExecutionReceiptStatus, FieldSchema, ParameterSchema,
    PluginManifest, PluginSinkDeclaration, PluginSinkWriteMode, ProviderAdapterKind,
    ProviderCapability, ProviderDispatchError, ProviderEndpointDispatcher, ProviderEndpointHost,
    ProviderEndpointPolicy, ProviderEndpointRegistry, ProviderEndpointStreamHost,
    ProviderHostCapability, ProviderHostError, ProviderMetadata, SharedSinkBoundsFacts,
    SharedSinkFormat, SharedSinkPolicyFacts, SharedSinkTargetFacts, SharedSinkTargetKind,
    SharedSinkWriteMode, SinkRequest, SinkResponse, SinkStreamRequest, SinkStreamSummary,
    SourceBatch, SourceRequest, SourceResponse, SourceStreamRequest, SourceStreamSummary,
    TableSchema, TableSchemaRef, TransformBatch, TransformRequest, TransformResponse,
    TransformStreamRequest, TransformStreamSummary, PLUGIN_ABI_VERSION,
};
use seaglass_types::parsed::TransformationType;

fn encode_arrow_ipc(df: &DataFrame) -> DataPlanePayload {
    let mut bytes = Vec::new();
    let mut cloned = df.clone();
    IpcWriter::new(&mut bytes)
        .finish(&mut cloned)
        .expect("encode arrow ipc");
    let data_hash = process_port_blake3_hex(&bytes);
    DataPlanePayload {
        format: DataPlaneFormat::ArrowIpc,
        byte_count: u64::try_from(bytes.len()).expect("u64"),
        row_count: Some(u64::try_from(df.height()).expect("u64")),
        schema_hash: process_port_blake3_hex(format!("{:?}", df.schema()).as_bytes()),
        data_hash,
        artifact_ref: None,
        bytes: Some(bytes),
    }
}

fn ok_receipt(
    provider: &str,
    operation: &str,
    mode: ExecutionMode,
    params_hash: String,
    input_hash: Option<String>,
    output_hash: Option<String>,
) -> ExecutionReceipt {
    ExecutionReceipt {
        provider: provider.to_string(),
        provider_version: "1.0.0".to_string(),
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        operation: operation.to_string(),
        mode,
        product_kind: None,
        artifact_fingerprint: None,
        manifest_fingerprint: None,
        policy_fingerprint: None,
        runtime_budget_identity: None,
        adapter_fingerprint: None,
        params_hash,
        input_schema_hash: None,
        input_data_hash: input_hash,
        plan_hash: None,
        runner_hash: None,
        output_schema_hash: None,
        output_data_hash: output_hash,
        capabilities_used: vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
            ProviderCapability::ProcessSpawn,
            ProviderCapability::ChunkedStreaming,
        ],
        cache_decision: CacheDecision::NotEligible,
        cache_denial_reason: None,
        endpoint_ref: Some(format!("redacted:Wave12:{operation}")),
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status: ExecutionReceiptStatus::Succeeded,
        diagnostics: Vec::new(),
        provenance_edges: Vec::new(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ObservedProjection {
    Uncalled,
    AllColumns,
    Subset(Vec<String>),
}

#[derive(Debug)]
struct Wave12MockHost {
    declared_source_schema: TableSchemaRef,
    source_batches: Vec<DataFrame>,
    observed_projected_columns: Mutex<ObservedProjection>,
    observed_sink_batch_rows: Mutex<Vec<u64>>,
}

impl Wave12MockHost {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: ProviderMetadata {
                name: "wave12-port".to_string(),
                version: "1.0.0".to_string(),
                display_name: "Wave 12 Port".to_string(),
                description: "Streaming & projection test double".to_string(),
                adapter: ProviderAdapterKind::Process,
                capabilities: vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::SinkWrite,
                    ProviderCapability::ProcessSpawn,
                    ProviderCapability::ChunkedStreaming,
                ],
            },
            operations: Vec::new(),
            source_endpoints: vec![EndpointMetadata {
                name: "rows".to_string(),
                mode: EndpointMode::Source,
                display_name: "Rows".to_string(),
                description: "Rows".to_string(),
                parameter_schema: ParameterSchema {
                    fields: Vec::new(),
                    allow_extra: false,
                },
                table_schema: self.declared_source_schema.clone(),
                capabilities: vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::ProcessSpawn,
                    ProviderCapability::ChunkedStreaming,
                ],
                sink_declaration: None,
            }],
            sink_endpoints: vec![EndpointMetadata {
                name: "write".to_string(),
                mode: EndpointMode::Sink,
                display_name: "Write".to_string(),
                description: "Write".to_string(),
                parameter_schema: ParameterSchema {
                    fields: Vec::new(),
                    allow_extra: false,
                },
                table_schema: TableSchemaRef::Any,
                capabilities: vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::ProcessSpawn,
                    ProviderCapability::ChunkedStreaming,
                ],
                sink_declaration: Some(PluginSinkDeclaration {
                    mode: PluginSinkWriteMode::DryRunOnly,
                    supports_dry_run: true,
                    requires_idempotency_key: false,
                    supports_retry: false,
                    supports_transactional_commit: false,
                    supports_rollback: false,
                    idempotency_key_scope: None,
                }),
            }],
            transform_endpoints: Vec::new(),
        }
    }
}

impl ProviderEndpointRegistry for Wave12MockHost {
    fn resolve_source_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        let manifest = self.manifest();
        (manifest.provider.name == provider && endpoint == "rows")
            .then(|| (manifest.clone(), manifest.source_endpoints[0].clone()))
    }

    fn resolve_sink_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        let manifest = self.manifest();
        (manifest.provider.name == provider && endpoint == "write")
            .then(|| (manifest.clone(), manifest.sink_endpoints[0].clone()))
    }

    fn resolve_transform_endpoint(
        &self,
        _provider: &str,
        _endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        None
    }
}

impl ProviderEndpointDispatcher for Wave12MockHost {
    fn source(&self, _request: SourceRequest) -> Result<SourceResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("use stream_host"))
    }

    fn sink(&self, _request: SinkRequest) -> Result<SinkResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("use stream_host"))
    }

    fn transform(
        &self,
        _request: TransformRequest,
    ) -> Result<TransformResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("unused"))
    }
}

impl ProviderEndpointHost for Wave12MockHost {
    fn endpoint_policy(&self) -> ProviderEndpointPolicy {
        ProviderEndpointPolicy::new(
            AbiLimits {
                max_name_bytes: 128,
                max_parameters: 16,
                max_plan_depth: 32,
                max_plan_steps: 256,
                max_payload_bytes: 4 * 1024 * 1024,
                max_rows: 10_000,
                max_endpoint_bytes: 512,
            },
            vec![
                ProviderCapability::SourceRead,
                ProviderCapability::SinkWrite,
                ProviderCapability::ProcessSpawn,
                ProviderCapability::ChunkedStreaming,
            ],
        )
    }

    fn endpoint_policy_for_provider(&self, _provider: &str) -> ProviderEndpointPolicy {
        self.endpoint_policy()
    }

    fn validate_source_invocation(
        &self,
        _endpoint: &ProviderEndpointSpec,
        _params: &BTreeMap<String, AbiValue>,
    ) -> Result<(), ProviderHostError> {
        Ok(())
    }

    fn sink_facts(
        &self,
        _endpoint: &ProviderEndpointSpec,
        max_rows: u64,
        max_bytes: u64,
    ) -> Result<SharedSinkPolicyFacts, ProviderHostError> {
        Ok(SharedSinkPolicyFacts {
            target: SharedSinkTargetFacts {
                kind: SharedSinkTargetKind::ExternalProcess,
                identity: "redacted:Wave12:write".to_string(),
                authority_ref: Some("redacted:Wave12:host".to_string()),
            },
            format: SharedSinkFormat::ArrowIpc,
            write_mode: SharedSinkWriteMode::DryRun,
            allow_overwrite: false,
            require_idempotency: false,
            idempotency_key: None,
            supports_retry: false,
            timeout_millis: Some(5_000),
            transaction_ref: None,
            bounds: SharedSinkBoundsFacts {
                max_rows: Some(max_rows),
                max_bytes: Some(max_bytes),
            },
            accepted_schema_columns: Vec::new(),
            redaction_fields: Vec::new(),
        })
    }

    fn validate_transform_invocation(
        &self,
        _endpoint: &ProviderEndpointSpec,
        _params: &BTreeMap<String, AbiValue>,
    ) -> Result<(), ProviderHostError> {
        Ok(())
    }

    fn preferred_data_plane_format(&self, _provider: &str) -> DataPlaneFormat {
        DataPlaneFormat::ArrowIpc
    }

    fn stream_host(&self) -> Option<&dyn ProviderEndpointStreamHost> {
        Some(self)
    }
}

impl ProviderEndpointStreamHost for Wave12MockHost {
    fn supports_chunked_streaming(&self, provider: &str) -> bool {
        provider == "wave12-port"
    }

    fn source_stream(
        &self,
        stream_req: SourceStreamRequest,
        on_batch: &mut dyn FnMut(SourceBatch) -> Result<(), ProviderDispatchError>,
    ) -> Result<SourceStreamSummary, ProviderDispatchError> {
        *self
            .observed_projected_columns
            .lock()
            .expect("lock projected") = match &stream_req.projected_columns {
            Some(cols) => ObservedProjection::Subset(cols.clone()),
            None => ObservedProjection::AllColumns,
        };
        let params_hash =
            process_port_blake3_hex(&serde_json::to_vec(&stream_req.request.params).expect("json"));
        let chunked = self.source_batches.len() > 1;
        let mut rolling: Option<String> = None;
        let mut last_single_hash = String::new();
        for (idx, batch_df) in self.source_batches.iter().enumerate() {
            let projected_df = match stream_req.projected_columns.as_deref() {
                Some(cols) => batch_df.select(cols).expect("select projected columns"),
                None => batch_df.clone(),
            };
            let output = encode_arrow_ipc(&projected_df);
            let output_schema = dataframe_to_table_schema(&projected_df);
            let batch_index = u64::try_from(idx).expect("u64");
            let is_final = idx + 1 == self.source_batches.len();
            if chunked {
                rolling = Some(stream_rolling_blake3_step(
                    rolling.as_deref(),
                    batch_index,
                    &output.data_hash,
                ));
            } else {
                last_single_hash = output.data_hash.clone();
            }
            on_batch(SourceBatch {
                output,
                output_schema,
                batch_index,
                is_final,
            })?;
        }
        let expected_hash = if chunked {
            rolling.expect("chunked rolling hash")
        } else {
            last_single_hash
        };
        let receipt = ok_receipt(
            &stream_req.request.provider,
            &stream_req.request.endpoint,
            ExecutionMode::SourceRead,
            params_hash,
            None,
            Some(expected_hash.clone()),
        );
        Ok(SourceStreamSummary {
            receipt,
            expected_output_data_hash: expected_hash,
            batch_count: u64::try_from(self.source_batches.len()).expect("u64"),
            chunked,
        })
    }

    fn sink_stream(
        &self,
        request: SinkStreamRequest,
        next_batch: &mut dyn FnMut(
            u64,
        ) -> Result<
            Option<(DataPlanePayload, bool)>,
            ProviderDispatchError,
        >,
    ) -> Result<SinkStreamSummary, ProviderDispatchError> {
        let params_hash =
            process_port_blake3_hex(&serde_json::to_vec(&request.params).expect("json"));
        let mut rolling: Option<String> = None;
        let mut count = 0_u64;
        loop {
            let Some((payload, is_final)) = next_batch(count)? else {
                return Err(ProviderDispatchError::provider("missing final batch"));
            };
            self.observed_sink_batch_rows
                .lock()
                .expect("lock sink rows")
                .push(payload.row_count.unwrap_or(0));
            rolling = Some(stream_rolling_blake3_step(
                rolling.as_deref(),
                count,
                &payload.data_hash,
            ));
            count = count.saturating_add(1);
            if is_final {
                let final_hash = rolling.expect("rolling hash");
                let receipt = ok_receipt(
                    &request.provider,
                    &request.endpoint,
                    ExecutionMode::SinkWrite,
                    params_hash,
                    Some(final_hash.clone()),
                    Some(final_hash.clone()),
                );
                return Ok(SinkStreamSummary {
                    receipt,
                    expected_input_data_hash: final_hash,
                    batch_count: count,
                });
            }
        }
    }

    fn transform_stream(
        &self,
        _request: TransformStreamRequest,
        _next_batch: &mut dyn FnMut(
            u64,
        ) -> Result<
            Option<(DataPlanePayload, bool)>,
            ProviderDispatchError,
        >,
        _on_batch: &mut dyn FnMut(TransformBatch) -> Result<(), ProviderDispatchError>,
    ) -> Result<TransformStreamSummary, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("unused in wave12 mock"))
    }
}

fn source_spec() -> ProviderEndpointSpec {
    ProviderEndpointSpec::new(ProviderEndpointRequest {
        provider: "wave12-port".to_string(),
        endpoint: "rows".to_string(),
        params: BTreeMap::new(),
    })
    .expect("source spec")
}

fn sink_spec() -> ProviderEndpointSpec {
    ProviderEndpointSpec::new(ProviderEndpointRequest {
        provider: "wave12-port".to_string(),
        endpoint: "write".to_string(),
        params: BTreeMap::new(),
    })
    .expect("sink spec")
}

fn projection_pipeline(endpoint: ProviderEndpointSpec) -> Pipeline {
    let mut node = Node::new("drop-unused".try_into().expect("id"), "Drop unused");
    let mut remove = Transformation::new(
        TransformationType::RemoveColumn.as_str(),
        "",
        "Drop unused_note",
    );
    let mut params = std::collections::HashMap::new();
    params.insert("columns".to_string(), "unused_note".to_string());
    remove.params = Some(params);
    node.transformations.push(remove);
    let mut pipeline = Pipeline::with_nodes(vec![node]);
    pipeline.io = IoConfig {
        input: InputEndpoint::Provider(endpoint),
        ..IoConfig::default()
    };
    pipeline
}

#[test]
fn planner_projection_pushdown_forwards_minimal_columns_and_preserves_any_schema() {
    let batch = df![
        "id" => [1_i64, 2_i64],
        "name" => ["alpha", "beta"],
        "unused_note" => ["x", "y"]
    ]
    .expect("df");
    let declared = TableSchemaRef::Schema(TableSchema {
        fields: vec![
            FieldSchema {
                name: "id".to_string(),
                data_type: AbiDataType::Int64,
                nullable: false,
            },
            FieldSchema {
                name: "name".to_string(),
                data_type: AbiDataType::Utf8,
                nullable: false,
            },
            FieldSchema {
                name: "unused_note".to_string(),
                data_type: AbiDataType::Utf8,
                nullable: false,
            },
        ],
    });
    let host_typed = Arc::new(Wave12MockHost {
        declared_source_schema: declared,
        source_batches: vec![batch.clone()],
        observed_projected_columns: Mutex::new(ObservedProjection::Uncalled),
        observed_sink_batch_rows: Mutex::new(Vec::new()),
    });
    let mut pipeline = projection_pipeline(source_spec());
    let options = ExecutionOptions {
        execution_timestamp: Some(
            chrono::Utc
                .with_ymd_and_hms(2026, 8, 15, 12, 0, 0)
                .single()
                .expect("ts"),
        ),
        provider_host: Some(ProviderHostCapability(host_typed.clone())),
        ..ExecutionOptions::default()
    };
    let result =
        execute_pipeline_with_options(&mut pipeline, None, options).expect("execute projected");
    assert_eq!(
        *host_typed.observed_projected_columns.lock().expect("lock"),
        ObservedProjection::Subset(vec!["id".to_string(), "name".to_string()])
    );
    let out_cols: Vec<&str> = result
        .output
        .columns()
        .iter()
        .map(|col| col.name().as_str())
        .collect();
    assert_eq!(out_cols, vec!["id", "name"]);

    let host_any = Arc::new(Wave12MockHost {
        declared_source_schema: TableSchemaRef::Any,
        source_batches: vec![batch],
        observed_projected_columns: Mutex::new(ObservedProjection::Uncalled),
        observed_sink_batch_rows: Mutex::new(Vec::new()),
    });
    let mut pipeline_any = projection_pipeline(source_spec());
    let options_any = ExecutionOptions {
        execution_timestamp: Some(
            chrono::Utc
                .with_ymd_and_hms(2026, 8, 15, 12, 0, 0)
                .single()
                .expect("ts"),
        ),
        provider_host: Some(ProviderHostCapability(host_any.clone())),
        ..ExecutionOptions::default()
    };
    let result_any =
        execute_pipeline_with_options(&mut pipeline_any, None, options_any).expect("execute any");
    assert_eq!(
        *host_any.observed_projected_columns.lock().expect("lock"),
        ObservedProjection::AllColumns
    );
    assert_eq!(result_any.output.height(), 2);
}

#[test]
fn chunked_source_and_sink_streaming_roundtrip_polars_dataframes() {
    let b0 = df!["id" => [1_i64, 2_i64], "name" => ["a", "b"]].expect("b0");
    let b1 = df!["id" => [3_i64, 4_i64], "name" => ["c", "d"]].expect("b1");
    let host = Arc::new(Wave12MockHost {
        declared_source_schema: TableSchemaRef::Any,
        source_batches: vec![b0, b1],
        observed_projected_columns: Mutex::new(ObservedProjection::Uncalled),
        observed_sink_batch_rows: Mutex::new(Vec::new()),
    });
    let cap = ProviderHostCapability(host.clone());
    let (frame, src_receipt) =
        read_source_with_projection(&source_spec(), &cap, None).expect("chunked source read");
    assert_eq!(frame.height(), 4);
    assert_eq!(src_receipt.status, ExecutionReceiptStatus::Succeeded);

    let sink_df = df![
        "id" => [10_i64, 20, 30, 40, 50],
        "name" => ["r0", "r1", "r2", "r3", "r4"]
    ]
    .expect("sink df");
    let plan = plan_sink(&sink_spec(), &cap, 1000, 1024 * 1024).expect("plan sink");
    let sink_receipt =
        write_sink_chunked(&sink_spec(), &cap, &sink_df, &plan, 2).expect("chunked sink write");
    assert_eq!(sink_receipt.status, ExecutionReceiptStatus::Succeeded);
    assert_eq!(
        *host.observed_sink_batch_rows.lock().expect("lock"),
        vec![2, 2, 1]
    );
}
