use std::collections::BTreeMap;
use std::sync::{Arc, Barrier, Mutex};

use chrono::TimeZone;
use polars::df;
use polars::prelude::{DataFrame, IpcReader, IpcWriter, SerReader, SerWriter};
use seaglass_kernel::pipeline::config::{ProviderEndpointRequest, ProviderEndpointSpec};
use seaglass_kernel::pipeline::{InputEndpoint, PROVIDER_TRANSFORM_TYPE_NAME};
use seaglass_pipeline::executor::{execute_pipeline_with_options, ExecutionOptions};
use seaglass_pipeline::provider_execution::{apply_transform_chunked, dataframe_to_table_schema};
use seaglass_pipeline::streaming::StreamingConfig;
use seaglass_pipeline::{Node, Pipeline, Transformation};
use seaglass_registry_model::{
    process_port_blake3_hex, stream_rolling_blake3_step, AbiLimits, AbiProvenanceEdge, AbiValue,
    CacheDecision, DataPlaneFormat, DataPlanePayload, EndpointMetadata, EndpointMode,
    ExecutionMode, ExecutionReceipt, ExecutionReceiptStatus, ParameterSchema, PluginManifest,
    ProviderAdapterKind, ProviderCapability, ProviderDispatchError, ProviderEndpointDispatcher,
    ProviderEndpointHost, ProviderEndpointPolicy, ProviderEndpointRegistry,
    ProviderEndpointStreamHost, ProviderHostCapability, ProviderHostError, ProviderMetadata,
    SharedSinkPolicyFacts, SinkRequest, SinkResponse, SinkStreamRequest, SinkStreamSummary,
    SourceBatch, SourceRequest, SourceResponse, SourceStreamRequest, SourceStreamSummary,
    TableSchemaRef, TransformBatch, TransformRequest, TransformResponse, TransformStreamRequest,
    TransformStreamSummary, PLUGIN_ABI_VERSION,
};

fn encode_ipc(df: &DataFrame) -> DataPlanePayload {
    let mut bytes = Vec::new();
    let mut cloned = df.clone();
    IpcWriter::new(&mut bytes).finish(&mut cloned).unwrap();
    let hash = process_port_blake3_hex(&bytes);
    DataPlanePayload {
        format: DataPlaneFormat::ArrowIpc,
        byte_count: u64::try_from(bytes.len()).unwrap(),
        row_count: Some(u64::try_from(df.height()).unwrap()),
        schema_hash: process_port_blake3_hex(format!("{:?}", df.schema()).as_bytes()),
        data_hash: hash,
        artifact_ref: None,
        bytes: Some(bytes),
    }
}

fn decode_ipc(payload: &DataPlanePayload) -> DataFrame {
    let bytes = payload.bytes.as_deref().unwrap();
    IpcReader::new(std::io::Cursor::new(bytes))
        .finish()
        .unwrap()
}

fn make_receipt(
    provider: &str,
    operation: &str,
    mode: ExecutionMode,
    params_hash: String,
    input_hash: Option<String>,
    output_hash: Option<String>,
    provenance_edges: Vec<AbiProvenanceEdge>,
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
            ProviderCapability::TransformExecute,
            ProviderCapability::ProcessSpawn,
            ProviderCapability::ChunkedStreaming,
        ],
        cache_decision: CacheDecision::NotEligible,
        cache_denial_reason: None,
        endpoint_ref: Some(format!("redacted:Wave16:{operation}")),
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status: ExecutionReceiptStatus::Succeeded,
        diagnostics: Vec::new(),
        provenance_edges,
    }
}

#[derive(Debug)]
struct Wave16MockHost {
    sources: BTreeMap<String, DataFrame>,
    source_barrier: Option<Arc<Barrier>>,
    observed_transform_batches: Mutex<Vec<u64>>,
    enable_streaming: bool,
}

impl Wave16MockHost {
    fn manifest(&self) -> PluginManifest {
        let mut caps = vec![
            ProviderCapability::SourceRead,
            ProviderCapability::TransformExecute,
            ProviderCapability::ProcessSpawn,
        ];
        if self.enable_streaming {
            caps.push(ProviderCapability::ChunkedStreaming);
        }
        PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: ProviderMetadata {
                name: "wave16-port".to_string(),
                version: "1.0.0".to_string(),
                display_name: "Wave 16 Port".to_string(),
                description: "Streaming transform & parallel source test double".to_string(),
                adapter: ProviderAdapterKind::Process,
                capabilities: caps.clone(),
            },
            operations: Vec::new(),
            source_endpoints: self
                .sources
                .keys()
                .map(|name| EndpointMetadata {
                    name: name.clone(),
                    mode: EndpointMode::Source,
                    display_name: name.clone(),
                    description: name.clone(),
                    parameter_schema: ParameterSchema {
                        fields: Vec::new(),
                        allow_extra: false,
                    },
                    table_schema: TableSchemaRef::Any,
                    capabilities: vec![
                        ProviderCapability::SourceRead,
                        ProviderCapability::ProcessSpawn,
                    ],
                    sink_declaration: None,
                })
                .collect(),
            sink_endpoints: Vec::new(),
            transform_endpoints: vec![EndpointMetadata {
                name: "double_amount".to_string(),
                mode: EndpointMode::Transform,
                display_name: "Double Amount".to_string(),
                description: "Doubles amount into net_amount".to_string(),
                parameter_schema: ParameterSchema {
                    fields: Vec::new(),
                    allow_extra: false,
                },
                table_schema: TableSchemaRef::Any,
                capabilities: caps,
                sink_declaration: None,
            }],
        }
    }
}

impl ProviderEndpointRegistry for Wave16MockHost {
    fn resolve_source_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        let manifest = self.manifest();
        if manifest.provider.name != provider {
            return None;
        }
        let ep = manifest
            .source_endpoints
            .iter()
            .find(|item| item.name == endpoint)?
            .clone();
        Some((manifest, ep))
    }

    fn resolve_sink_endpoint(
        &self,
        _provider: &str,
        _endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        None
    }

    fn resolve_transform_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(PluginManifest, EndpointMetadata)> {
        let manifest = self.manifest();
        if manifest.provider.name != provider {
            return None;
        }
        let ep = manifest
            .transform_endpoints
            .iter()
            .find(|item| item.name == endpoint)?
            .clone();
        Some((manifest, ep))
    }
}

fn transform_batch_frame(df: &DataFrame) -> DataFrame {
    let ids = df.column("id").unwrap().i64().unwrap();
    let doubled: Vec<i64> = df
        .column("amount")
        .unwrap()
        .i64()
        .unwrap()
        .into_no_null_iter()
        .map(|v| v * 2)
        .collect();
    df![
        "id" => ids.into_no_null_iter().collect::<Vec<i64>>(),
        "net_amount" => doubled,
    ]
    .unwrap()
}

impl ProviderEndpointDispatcher for Wave16MockHost {
    fn source(&self, request: SourceRequest) -> Result<SourceResponse, ProviderDispatchError> {
        if let Some(barrier) = self.source_barrier.as_ref() {
            barrier.wait();
        }
        let df = self
            .sources
            .get(&request.endpoint)
            .ok_or_else(|| ProviderDispatchError::provider("unknown source"))?;
        let output = encode_ipc(df);
        let output_schema = dataframe_to_table_schema(df);
        let params_hash = process_port_blake3_hex(&serde_json::to_vec(&request.params).unwrap());
        let edge =
            AbiProvenanceEdge::new(format!("{}_raw", request.endpoint), "id", "source_extract");
        let receipt = make_receipt(
            &request.provider,
            &request.endpoint,
            ExecutionMode::SourceRead,
            params_hash,
            None,
            Some(output.data_hash.clone()),
            vec![edge],
        );
        Ok(SourceResponse {
            output,
            output_schema,
            receipt,
        })
    }

    fn sink(&self, _request: SinkRequest) -> Result<SinkResponse, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("unused"))
    }

    fn transform(
        &self,
        request: TransformRequest,
    ) -> Result<TransformResponse, ProviderDispatchError> {
        let input_df = decode_ipc(&request.input);
        let out_df = transform_batch_frame(&input_df);
        let output = encode_ipc(&out_df);
        let output_schema = dataframe_to_table_schema(&out_df);
        let params_hash = process_port_blake3_hex(&serde_json::to_vec(&request.params).unwrap());
        let receipt = make_receipt(
            &request.provider,
            &request.endpoint,
            ExecutionMode::TransformExecute,
            params_hash,
            Some(request.input.data_hash),
            Some(output.data_hash.clone()),
            vec![AbiProvenanceEdge::new("amount", "net_amount", "multiply_2").with_rule_id("R-2")],
        );
        Ok(TransformResponse {
            output,
            output_schema,
            receipt,
        })
    }
}

impl ProviderEndpointHost for Wave16MockHost {
    fn endpoint_policy(&self) -> ProviderEndpointPolicy {
        let mut caps = vec![
            ProviderCapability::SourceRead,
            ProviderCapability::TransformExecute,
            ProviderCapability::ProcessSpawn,
        ];
        if self.enable_streaming {
            caps.push(ProviderCapability::ChunkedStreaming);
        }
        ProviderEndpointPolicy::new(
            AbiLimits {
                max_name_bytes: 128,
                max_parameters: 32,
                max_plan_depth: 16,
                max_plan_steps: 64,
                max_payload_bytes: 16 * 1024 * 1024,
                max_rows: 100_000,
                max_endpoint_bytes: 256,
            },
            caps,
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
        _max_rows: u64,
        _max_bytes: u64,
    ) -> Result<SharedSinkPolicyFacts, ProviderHostError> {
        Err(ProviderHostError::Configuration("unused".into()))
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
        self.enable_streaming.then_some(self)
    }
}

impl ProviderEndpointStreamHost for Wave16MockHost {
    fn supports_chunked_streaming(&self, provider: &str) -> bool {
        self.enable_streaming && provider == "wave16-port"
    }

    fn source_stream(
        &self,
        request: SourceStreamRequest,
        on_batch: &mut dyn FnMut(SourceBatch) -> Result<(), ProviderDispatchError>,
    ) -> Result<SourceStreamSummary, ProviderDispatchError> {
        let resp = self.source(request.request)?;
        let expected_output_data_hash = resp.output.data_hash.clone();
        on_batch(SourceBatch {
            output: resp.output,
            output_schema: resp.output_schema,
            batch_index: 0,
            is_final: true,
        })?;
        Ok(SourceStreamSummary {
            receipt: resp.receipt,
            expected_output_data_hash,
            batch_count: 1,
            chunked: false,
        })
    }

    fn sink_stream(
        &self,
        _request: SinkStreamRequest,
        _next_batch: &mut dyn FnMut(
            u64,
        ) -> Result<
            Option<(DataPlanePayload, bool)>,
            ProviderDispatchError,
        >,
    ) -> Result<SinkStreamSummary, ProviderDispatchError> {
        Err(ProviderDispatchError::provider("unused"))
    }

    fn transform_stream(
        &self,
        request: TransformStreamRequest,
        next_batch: &mut dyn FnMut(
            u64,
        ) -> Result<
            Option<(DataPlanePayload, bool)>,
            ProviderDispatchError,
        >,
        on_batch: &mut dyn FnMut(TransformBatch) -> Result<(), ProviderDispatchError>,
    ) -> Result<TransformStreamSummary, ProviderDispatchError> {
        let params_hash = process_port_blake3_hex(&serde_json::to_vec(&request.params).unwrap());
        let mut rolling_in: Option<String> = None;
        let mut rolling_out: Option<String> = None;
        let mut idx = 0_u64;
        loop {
            let Some((in_payload, is_final)) = next_batch(idx)? else {
                return Err(ProviderDispatchError::provider("missing final batch"));
            };
            self.observed_transform_batches
                .lock()
                .unwrap()
                .push(in_payload.row_count.unwrap_or(0));
            rolling_in = Some(stream_rolling_blake3_step(
                rolling_in.as_deref(),
                idx,
                &in_payload.data_hash,
            ));
            let in_df = decode_ipc(&in_payload);
            let out_df = transform_batch_frame(&in_df);
            let out_payload = encode_ipc(&out_df);
            let out_schema = dataframe_to_table_schema(&out_df);
            rolling_out = Some(stream_rolling_blake3_step(
                rolling_out.as_deref(),
                idx,
                &out_payload.data_hash,
            ));
            on_batch(TransformBatch {
                output: out_payload,
                output_schema: out_schema,
                batch_index: idx,
                is_final,
            })?;
            idx = idx.saturating_add(1);
            if is_final {
                let in_root = rolling_in.unwrap();
                let out_root = rolling_out.unwrap();
                let receipt = make_receipt(
                    &request.provider,
                    &request.endpoint,
                    ExecutionMode::TransformExecute,
                    params_hash,
                    Some(in_root.clone()),
                    Some(out_root.clone()),
                    vec![AbiProvenanceEdge::new("amount", "net_amount", "multiply_2")
                        .with_rule_id("R-2")],
                );
                return Ok(TransformStreamSummary {
                    receipt,
                    expected_input_data_hash: in_root,
                    expected_output_data_hash: out_root,
                    batch_count: idx,
                });
            }
        }
    }
}

#[test]
fn mid_dag_chunked_transform_and_parallel_source_fanout_with_provenance() {
    let mut sources = BTreeMap::new();
    sources.insert(
        "src_a".to_string(),
        df!["id" => [1_i64, 2, 3, 4, 5], "amount" => [10_i64, 20, 30, 40, 50]].unwrap(),
    );
    sources.insert(
        "src_b".to_string(),
        df!["id" => [1_i64, 2, 3, 4, 5], "bonus" => [1_i64, 2, 3, 4, 5]].unwrap(),
    );
    sources.insert(
        "src_c".to_string(),
        df!["id" => [1_i64, 2, 3, 4, 5], "tier" => ["A", "B", "A", "B", "C"]].unwrap(),
    );

    // Barrier of 3 guarantees all 3 named sources execute truly in parallel under std::thread::scope.
    let mock = Arc::new(Wave16MockHost {
        sources,
        source_barrier: Some(Arc::new(Barrier::new(3))),
        observed_transform_batches: Mutex::new(Vec::new()),
        enable_streaming: true,
    });
    let cap = ProviderHostCapability(Arc::clone(&mock) as Arc<dyn ProviderEndpointHost>);

    let mut source_endpoints = BTreeMap::new();
    for alias in ["src_c", "src_a", "src_b"] {
        source_endpoints.insert(
            alias.to_string(),
            ProviderEndpointSpec::new(ProviderEndpointRequest {
                provider: "wave16-port".to_string(),
                endpoint: alias.to_string(),
                params: BTreeMap::new(),
            })
            .unwrap(),
        );
    }

    let mut join_node = Node::new("joined".try_into().unwrap(), "Joined");
    let mut sql = Transformation::new("SqlQuery", "*", "join parallel sources");
    sql.index = 0;
    sql.params = Some(std::collections::HashMap::from([(
        "query".to_string(),
        "SELECT input.id, input.amount + src_b.bonus AS amount FROM input JOIN src_a ON input.id = src_a.id JOIN src_b ON input.id = src_b.id JOIN src_c ON input.id = src_c.id ORDER BY input.id".to_string(),
    )]));
    let mut xform = Transformation::new(PROVIDER_TRANSFORM_TYPE_NAME, "*", "double amount");
    xform.index = 1;
    xform.params = Some(std::collections::HashMap::from([
        ("provider".to_string(), "wave16-port".to_string()),
        ("endpoint".to_string(), "double_amount".to_string()),
    ]));
    join_node.transformations = vec![sql, xform];

    let mut pipeline = Pipeline::with_nodes(vec![join_node]);
    let primary_df =
        df!["id" => [1_i64, 2, 3, 4, 5], "amount" => [10_i64, 20, 30, 40, 50]].unwrap();
    pipeline.io.input = InputEndpoint::None;
    pipeline.io.source_endpoints = source_endpoints;

    let options = ExecutionOptions {
        provider_host: Some(cap.clone()),
        execution_timestamp: Some(chrono::Utc.with_ymd_and_hms(2026, 12, 18, 0, 0, 0).unwrap()),
        streaming_config: Some(StreamingConfig {
            enabled: true,
            chunk_size: 2,
            ..StreamingConfig::default()
        }),
        ..ExecutionOptions::default()
    };

    let result = execute_pipeline_with_options(&mut pipeline, Some(primary_df), options).unwrap();
    let net: Vec<i64> = result
        .output
        .column("net_amount")
        .unwrap()
        .i64()
        .unwrap()
        .into_no_null_iter()
        .collect();
    assert_eq!(net, vec![22, 44, 66, 88, 110]);
    assert_eq!(
        *mock.observed_transform_batches.lock().unwrap(),
        vec![2, 2, 1]
    );

    // Verify deterministic key-ordered source receipts and aggregated provenance edges.
    let source_ops: Vec<&str> = result
        .receipt
        .provider_sources
        .iter()
        .map(|s| s.operation.as_str())
        .collect();
    assert_eq!(source_ops, vec!["src_a", "src_b", "src_c"]);
    assert_eq!(result.receipt.provenance_edges.len(), 4);
    assert_eq!(
        result.receipt.provenance_edges[0].source_column,
        "src_a_raw"
    );
    assert_eq!(result.receipt.provenance_edges[3].source_column, "amount");
    assert_eq!(
        result.receipt.provenance_edges[3].target_column,
        "net_amount"
    );
    assert_eq!(
        result.receipt.provenance_edges[3].rule_id.as_deref(),
        Some("R-2")
    );

    // Verify apply_transform_chunked falls back cleanly to InvokeTransform when streaming is disabled.
    let fallback_mock = Arc::new(Wave16MockHost {
        sources: BTreeMap::new(),
        source_barrier: None,
        observed_transform_batches: Mutex::new(Vec::new()),
        enable_streaming: false,
    });
    let fallback_cap =
        ProviderHostCapability(Arc::clone(&fallback_mock) as Arc<dyn ProviderEndpointHost>);
    let ep = ProviderEndpointSpec::new(ProviderEndpointRequest {
        provider: "wave16-port".to_string(),
        endpoint: "double_amount".to_string(),
        params: BTreeMap::new(),
    })
    .unwrap();
    let input_df = df!["id" => [1_i64, 2, 3], "amount" => [5_i64, 6, 7]].unwrap();
    let (out_df, receipt) =
        apply_transform_chunked(&ep, &fallback_cap, &input_df, "n1", 2).unwrap();
    assert_eq!(out_df.height(), 3);
    assert_eq!(
        fallback_mock
            .observed_transform_batches
            .lock()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(receipt.provenance_edges.len(), 1);
}
