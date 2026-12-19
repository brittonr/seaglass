use chrono::TimeZone;

const MAX_NAME_BYTES: u32 = 128;
const MAX_PARAMETERS: u32 = 16;
const MAX_PLAN_DEPTH: u32 = 32;
const MAX_PLAN_STEPS: u32 = 256;
const MAX_ENDPOINT_BYTES: u32 = 512;
const SINK_TIMEOUT_MILLIS: u64 = 5_000;
const TEST_YEAR: i32 = 2026;
const TEST_MONTH: u32 = 8;
const TEST_DAY: u32 = 15;
const TEST_HOUR: u32 = 12;
const TEST_MINUTE: u32 = 0;
const TEST_SECOND: u32 = 0;

impl seaglass_registry_model::ProviderEndpointHost for crate::first::TestFixtureHost {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "ProviderEndpointHost::endpoint_policy trait method cannot be const fn"
        )
    )]
    fn endpoint_policy(&self) -> seaglass_registry_model::ProviderEndpointPolicy {
        let policy = seaglass_registry_model::ProviderEndpointPolicy::new(
            seaglass_registry_model::AbiLimits {
                max_name_bytes: MAX_NAME_BYTES,
                max_parameters: MAX_PARAMETERS,
                max_plan_depth: MAX_PLAN_DEPTH,
                max_plan_steps: MAX_PLAN_STEPS,
                max_payload_bytes: crate::first::MAX_PAYLOAD_BYTES,
                max_rows: self.max_rows,
                max_endpoint_bytes: MAX_ENDPOINT_BYTES,
            },
            vec![
                seaglass_registry_model::ProviderCapability::SourceRead,
                seaglass_registry_model::ProviderCapability::TransformExecute,
                seaglass_registry_model::ProviderCapability::SinkWrite,
                seaglass_registry_model::ProviderCapability::ProcessSpawn,
            ],
        );
        debug_assert!(self.max_rows > 0);
        debug_assert_eq!(policy.limits.max_endpoint_bytes, MAX_ENDPOINT_BYTES);
        policy
    }

    fn endpoint_policy_for_provider(
        &self,
        _provider: &str,
    ) -> seaglass_registry_model::ProviderEndpointPolicy {
        self.endpoint_policy()
    }

    fn validate_transform_invocation(
        &self,
        _endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
        _params: &std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
    ) -> Result<(), seaglass_registry_model::ProviderHostError> {
        Ok(())
    }

    fn validate_source_invocation(
        &self,
        _endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
        _params: &std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
    ) -> Result<(), seaglass_registry_model::ProviderHostError> {
        Ok(())
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "ProviderEndpointHost::stream_host trait method cannot be const fn"
        )
    )]
    fn stream_host(&self) -> Option<&dyn seaglass_registry_model::ProviderEndpointStreamHost> {
        None
    }

    fn sink_facts(
        &self,
        endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
        max_rows: u64,
        max_bytes: u64,
    ) -> Result<
        seaglass_registry_model::SharedSinkPolicyFacts,
        seaglass_registry_model::ProviderHostError,
    > {
        debug_assert!(max_rows > 0);
        debug_assert!(max_bytes > 0);
        let lane = endpoint
            .params()
            .get("lane")
            .map_or("default", String::as_str);
        Ok(seaglass_registry_model::SharedSinkPolicyFacts {
            target: seaglass_registry_model::SharedSinkTargetFacts {
                kind: seaglass_registry_model::SharedSinkTargetKind::ExternalProcess,
                identity: format!("redacted:Wave8Sink:{lane}"),
                authority_ref: Some("redacted:Wave8Authority:test".to_string()),
            },
            format: seaglass_registry_model::SharedSinkFormat::ArrowIpc,
            write_mode: seaglass_registry_model::SharedSinkWriteMode::DryRun,
            allow_overwrite: false,
            require_idempotency: false,
            idempotency_key: None,
            supports_retry: false,
            timeout_millis: Some(SINK_TIMEOUT_MILLIS),
            transaction_ref: None,
            bounds: seaglass_registry_model::SharedSinkBoundsFacts {
                max_rows: Some(max_rows.min(self.max_rows)),
                max_bytes: Some(max_bytes.min(crate::first::MAX_PAYLOAD_BYTES)),
            },
            accepted_schema_columns: Vec::new(),
            redaction_fields: Vec::new(),
        })
    }

    fn preferred_data_plane_format(
        &self,
        _provider: &str,
    ) -> seaglass_registry_model::DataPlaneFormat {
        self.preferred_format
    }
}

fn build_provider_endpoint(
    endpoint: &str,
    lane: Option<&str>,
) -> Result<seaglass_kernel::pipeline::config::ProviderEndpointSpec, Box<dyn std::error::Error>> {
    let mut params = std::collections::BTreeMap::new();
    if let Some(lane_value) = lane {
        params.insert("lane".to_string(), lane_value.to_string());
    }
    let spec = seaglass_kernel::pipeline::config::ProviderEndpointSpec::new(
        seaglass_kernel::pipeline::config::ProviderEndpointRequest {
            provider: crate::first::PROVIDER_NAME.to_string(),
            endpoint: endpoint.to_string(),
            params,
        },
    )?;
    Ok(spec)
}

fn build_join_and_score_node() -> Result<seaglass_types::pipeline::Node, Box<dyn std::error::Error>>
{
    let mut join_node =
        seaglass_types::pipeline::Node::new("join_and_score".try_into()?, "JoinAndScore");
    let mut sql = seaglass_types::pipeline::Transformation::new(
        "SqlQuery",
        "*",
        "join primary with named source",
    );
    sql.index = 0;
    sql.params = Some(std::collections::HashMap::from([(
        "query".to_string(),
        "SELECT input.id, lookup_depts.dept_name FROM input JOIN lookup_depts ON input.dept_code = lookup_depts.dept_code ORDER BY input.id".to_string(),
    )]));
    let mut provider_step = seaglass_types::pipeline::Transformation::new(
        "ProviderTransform",
        "*",
        "mid-pipeline score",
    );
    provider_step.index = 1;
    provider_step.params = Some(std::collections::HashMap::from([
        (
            "provider".to_string(),
            crate::first::PROVIDER_NAME.to_string(),
        ),
        ("endpoint".to_string(), "score_rows".to_string()),
        ("ruleset".to_string(), "strict".to_string()),
    ]));
    join_node.transformations = vec![sql, provider_step];
    debug_assert_ne!(join_node.transformations.len(), 0);
    debug_assert_eq!(join_node.transformations[0].index, 0);
    Ok(join_node)
}

pub(crate) fn build_fixture_pipeline(
) -> Result<seaglass_pipeline::Pipeline, Box<dyn std::error::Error>> {
    let primary_source = build_provider_endpoint("primary_rows", None)?;
    let lookup_source = build_provider_endpoint("lookup_table", None)?;
    let primary_sink = build_provider_endpoint("publish_verdict", Some("primary"))?;
    let audit_sink = build_provider_endpoint("publish_verdict", Some("audit"))?;
    let join_node = build_join_and_score_node()?;

    let mut pipeline = seaglass_pipeline::Pipeline::with_nodes(vec![join_node]);
    pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Provider(primary_source);
    pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::Provider(primary_sink);
    pipeline.io.source_endpoints =
        std::collections::BTreeMap::from([("lookup_depts".to_string(), lookup_source)]);
    pipeline.io.sink_endpoints =
        std::collections::BTreeMap::from([("audit_lane".to_string(), audit_sink)]);
    debug_assert_eq!(pipeline.io.sink_endpoints.len(), 1);
    debug_assert_eq!(pipeline.io.source_endpoints.len(), 1);
    Ok(pipeline)
}

pub(crate) fn timestamped_options(
    host: crate::first::TestFixtureHost,
) -> Result<seaglass_pipeline::executor::ExecutionOptions, Box<dyn std::error::Error>> {
    let timestamp = chrono::Utc
        .with_ymd_and_hms(
            TEST_YEAR,
            TEST_MONTH,
            TEST_DAY,
            TEST_HOUR,
            TEST_MINUTE,
            TEST_SECOND,
        )
        .single()
        .ok_or("valid timestamp")?;
    let mut options = seaglass_pipeline::executor::ExecutionOptions::new();
    options.execution_timestamp = Some(timestamp);
    options.provider_host = Some(seaglass_registry_model::ProviderHostCapability(
        std::sync::Arc::new(host),
    ));
    Ok(options)
}
