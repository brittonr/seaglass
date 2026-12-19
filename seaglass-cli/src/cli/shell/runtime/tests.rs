const RT7_CACHE_SIZE_MB: u64 = 1_000;
const RT7_CACHE_EXPIRATION_SECONDS: u64 = 86_400;

fn runner_matches(args: &[&str]) -> clap::ArgMatches {
    clap::Command::new("runner")
        .arg(clap::Arg::new("pipeline").short('p').long("pipeline"))
        .arg(clap::Arg::new("input").short('i').long("input"))
        .arg(clap::Arg::new("output").short('o').long("output"))
        .arg(
            clap::Arg::new("enable-cache")
                .long("enable-cache")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(clap::Arg::new("cache-dir").long("cache-dir"))
        .arg(
            clap::Arg::new("overwrite")
                .long("overwrite")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            clap::Arg::new("dry-run")
                .long("dry-run")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(clap::Arg::new("execution-timestamp").long("execution-timestamp"))
        .arg(clap::Arg::new("audit-receipt").long("audit-receipt"))
        .arg(
            clap::Arg::new("no-lazy")
                .long("no-lazy")
                .action(clap::ArgAction::SetTrue),
        )
        .get_matches_from(args)
}

#[test]
fn shared_options_parse_fixed_replay_controls() {
    let matches = runner_matches(&[
        "runner",
        "-p",
        "pipeline.ncl",
        "--enable-cache",
        "--cache-dir",
        "cache-store",
        "--execution-timestamp",
        "2026-05-05T00:00:00Z",
        "--no-lazy",
    ]);
    let request = super::ExecutionRequest::from_matches(&matches).expect("request should parse");
    assert_eq!(
        request.pipeline_path,
        std::path::PathBuf::from("pipeline.ncl")
    );
    assert_eq!(
        request.options.cache_dir,
        Some(std::path::PathBuf::from("cache-store"))
    );
    assert_eq!(
        request
            .options
            .execution_timestamp
            .map(|timestamp| timestamp.to_rfc3339()),
        Some("2026-05-05T00:00:00+00:00".to_string())
    );
    assert!(request.options.require_explicit_execution_timestamp);
    assert!(request.options.enable_cache);
    assert!(request.options.no_lazy);
}

#[test]
fn file_runtime_request_lowers_cli_paths_to_runtime_port() {
    let matches = runner_matches(&[
        "runner",
        "-p",
        "pipeline.ncl",
        "--input",
        "input.csv",
        "--output",
        "output.csv",
        "--overwrite",
        "--execution-timestamp",
        "2026-05-05T00:00:00Z",
    ]);
    let request = super::ExecutionRequest::from_matches(&matches).expect("request should parse");

    let runtime_request = request.into_file_runtime_request();

    assert_eq!(
        runtime_request.pipeline_path,
        std::path::PathBuf::from("pipeline.ncl")
    );
    assert_eq!(
        runtime_request.input_path_override,
        Some(std::path::PathBuf::from("input.csv"))
    );
    assert_eq!(
        runtime_request.output_path_override,
        Some(std::path::PathBuf::from("output.csv"))
    );
    assert!(runtime_request.file_policy.require_input_file);
    assert!(runtime_request.file_policy.require_output_file);
    assert!(runtime_request.file_policy.verify_input_paths);
    assert!(
        runtime_request.options.allow_output_overwrite,
        "--overwrite must survive CLI option lowering"
    );
    assert!(
        runtime_request.file_policy.allow_output_overwrite,
        "--overwrite must grant explicit output replacement authority"
    );
}

#[test]
fn dry_run_preflights_existing_outputs_without_replace_authority() {
    let dry_run = runner_matches(&["runner", "-p", "pipeline.ncl", "--dry-run"]);
    let dry_run_request =
        super::ExecutionRequest::from_matches(&dry_run).expect("dry run should parse");
    assert!(dry_run_request.options.dry_run);
    assert!(
        dry_run_request.options.allow_output_overwrite,
        "a dry run must plan even when the destination file exists"
    );

    let plain = runner_matches(&["runner", "-p", "pipeline.ncl"]);
    let plain_request = super::ExecutionRequest::from_matches(&plain).expect("run should parse");
    assert!(
        !plain_request.options.allow_output_overwrite,
        "a real run must still require explicit overwrite authority"
    );
}

#[test]
fn runtime_request_rejects_missing_pipeline_arg() {
    let matches = runner_matches(&["runner"]);
    let error = super::ExecutionRequest::from_matches(&matches)
        .expect_err("pipeline path should be required for runtime requests");

    assert!(error.to_string().to_lowercase().contains("pipeline"));
}

#[test]
fn shared_options_missing_runner_flags_default_safely() {
    let matches = runner_matches(&["runner", "-p", "pipeline.ncl"]);
    let request = super::ExecutionRequest::from_matches(&matches).expect("request should parse");
    let options = request.options.into_execution_options();
    assert!(!options.enable_cache);
    assert!(options.fully_lazy_execution);
    assert!(options.execution_timestamp.is_some());
    assert!(!options.require_explicit_execution_timestamp);
    assert_eq!(options.extension_policy, super::ExtensionPolicy::new());
}

#[test]
fn audit_receipt_requires_explicit_execution_timestamp() {
    let matches = runner_matches(&[
        "runner",
        "-p",
        "pipeline.ncl",
        "--audit-receipt",
        "receipt.json",
    ]);
    let error = super::ExecutionRequest::from_matches(&matches)
        .expect_err("audit receipts should require explicit replay timestamp");
    assert!(error
        .to_string()
        .contains("--audit-receipt requires explicit --execution-timestamp"));
}

#[test]
fn enabled_cache_configuration_reaches_the_runtime_request() {
    // Red-team RT-7 regression: --enable-cache --cache-dir must produce a
    // runtime request that carries a CacheConfig, or the runtime rejects it.
    let matches = runner_matches(&[
        "runner",
        "-p",
        "pipeline.ncl",
        "--enable-cache",
        "--cache-dir",
        "cache-store",
    ]);
    let request = super::ExecutionRequest::from_matches(&matches).expect("request should parse");

    let runtime_request = request.clone().into_file_runtime_request();
    assert!(
        runtime_request.options.enable_cache,
        "--enable-cache must be forwarded"
    );
    assert!(
        runtime_request.options.cache_config.is_some(),
        "--enable-cache --cache-dir must build a CacheConfig; see red-team RT-7"
    );
    let config = runtime_request
        .options
        .cache_config
        .expect("cache config must be present");
    assert_eq!(
        config.cache_dir,
        std::path::PathBuf::from("cache-store"),
        "cache dir must be forwarded verbatim"
    );

    // End-to-end seam check (RT-7): direct facade construction with an
    // explicit CacheConfig must prepare successfully. This isolates whether
    // the runtime facade drops the configuration, independent of the CLI.
    let scratch_root = std::path::Path::new("target/tmp");
    std::fs::create_dir_all(scratch_root).expect("RT-7 scratch root");
    let dir = tempfile::Builder::new()
        .prefix("rt7-cache-")
        .tempdir_in(scratch_root)
        .expect("unique RT-7 temp dir");
    let pipeline = dir.path().join("p.ncl");
    let output = dir.path().join("out.csv");
    let current_dir = std::env::current_dir().expect("test working directory");
    let output_override = output
        .strip_prefix(&current_dir)
        .expect("RT-7 output must stay inside the test working directory")
        .to_path_buf();
    std::fs::write(
        &pipeline,
        format!(
            "{{\n  io = {{ input_files = [], input_format = \"csv\", output_file = \"{}\", output_format = \"csv\" }},\n  metadata = {{ description = \"rt7\" }},\n  pipeline = [],\n  version = \"0.1.0\"\n}}\n",
            output.display()
        ),
    )
    .expect("write pipeline");
    let options = seaglass_runtime::ExecutionOptions {
        enable_cache: true,
        cache_config: Some(seaglass_runtime::CacheConfig {
            cache_dir: dir.path().join("cache"),
            max_size_mb: RT7_CACHE_SIZE_MB,
            expiration_seconds: RT7_CACHE_EXPIRATION_SECONDS,
            compress: true,
        }),
        // Real shells always derive or capture a timestamp; the engine
        // replay/audit path requires it for execution.
        execution_timestamp: Some("2026-05-05T00:00:00Z".parse().expect("fixed ts")),
        ..Default::default()
    };
    let file_request = seaglass_runtime::FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: pipeline.clone(),
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: Some(output_override),
        options,
        file_policy: seaglass_runtime::RuntimeFilePolicy {
            require_input_file: false,
            require_output_file: false,
            verify_input_paths: false,
            allow_output_overwrite: false,
            input_load_policy: None,
        },
    };
    let prepared = seaglass_runtime::prepare_file_runtime_request(file_request);
    let prepared = prepared.expect("enabled cache with config must prepare successfully");

    // RT-7 regression: the prepare/execute round-trip must NOT drop the cache
    // configuration. Before the fix this step returned
    // EnabledCacheMissingConfiguration; after the fix it must execute.
    let executed = seaglass_runtime::execute_prepared_file(prepared);
    executed.expect(
        "RT-7: an enabled cache with config must execute; the round-trip must retain the policy",
    );
}

fn local_endpoint(path: &str, sink: bool) -> seaglass_kernel::pipeline::ProviderEndpointSpec {
    use seaglass_connector_local_file::{
        LOCAL_FILE_FORMAT_PARAM, LOCAL_FILE_PATH_PARAM, LOCAL_FILE_PROVIDER_NAME,
        LOCAL_FILE_SINK_ENDPOINT, LOCAL_FILE_SOURCE_ENDPOINT,
    };
    seaglass_kernel::pipeline::ProviderEndpointSpec::new(
        seaglass_kernel::pipeline::ProviderEndpointRequest {
            provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
            endpoint: if sink {
                LOCAL_FILE_SINK_ENDPOINT
            } else {
                LOCAL_FILE_SOURCE_ENDPOINT
            }
            .to_string(),
            params: [
                (LOCAL_FILE_FORMAT_PARAM.to_string(), "parquet".to_string()),
                (LOCAL_FILE_PATH_PARAM.to_string(), path.to_string()),
            ]
            .into(),
        },
    )
    .expect("valid local endpoint")
}

#[test]
fn provider_preflight_rejects_forbidden_path_and_format_without_dispatch() {
    let root = tempfile::tempdir().unwrap();
    let host = seaglass_registry_model::ProviderHostCapability(std::sync::Arc::new(
        super::provider::CliLocalProviderHost::new(root.path().to_path_buf()).unwrap(),
    ));
    for (path, format) in [("../outside.parquet", "parquet"), ("safe.parquet", "csv")] {
        let mut endpoint = local_endpoint(path, false);
        endpoint
            .set_param(seaglass_kernel::pipeline::ProviderParameter {
                key: "format".into(),
                value: format.into(),
            })
            .unwrap();
        let error = seaglass_pipeline::provider_execution::validate_source(&endpoint, &host)
            .expect_err("invalid source must fail side-effect-free preflight");
        assert!(matches!(
            error,
            seaglass_pipeline::executor::ExecutorError::Configuration(_)
        ));
        let mut pipeline = seaglass_types::pipeline::Pipeline::new();
        pipeline.pipeline.push(seaglass_types::pipeline::Node::new(
            ("source").try_into().expect("valid fixture ID"),
            "Source",
        ));
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Provider(endpoint);
        let options = seaglass_pipeline::executor::ExecutionOptions {
            provider_host: Some(host.clone()),
            ..Default::default()
        };
        let preflight = seaglass_pipeline::executor::preflight_pipeline_with_options_and_facts(
            &mut pipeline,
            false,
            options,
            Default::default(),
        )
        .expect_err("invalid host-specific source must fail pipeline preflight");
        assert!(matches!(
            preflight,
            seaglass_pipeline::executor::ExecutorError::Configuration(_)
        ));
    }
    let valid_but_absent = local_endpoint("not-present.parquet", false);
    let mut pipeline = seaglass_types::pipeline::Pipeline::new();
    pipeline.pipeline.push(seaglass_types::pipeline::Node::new(
        ("source").try_into().expect("valid fixture ID"),
        "Source",
    ));
    pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Provider(valid_but_absent);
    seaglass_pipeline::executor::preflight_pipeline_with_options_and_facts(
        &mut pipeline,
        false,
        seaglass_pipeline::executor::ExecutionOptions {
            provider_host: Some(host),
            ..Default::default()
        },
        Default::default(),
    )
    .expect("valid absent source preflight must not open the source file");
}

#[test]
fn provider_source_rejects_compressed_parquet_expansion_before_materialization() {
    let root = tempfile::tempdir().unwrap();
    let repeated = vec!["a".repeat(128); 512];
    let mut frame = polars::df!("text" => repeated).unwrap();
    let file = std::fs::File::create(root.path().join("source.parquet")).unwrap();
    polars::prelude::ParquetWriter::new(file)
        .with_compression(polars::prelude::ParquetCompression::Snappy)
        .finish(&mut frame)
        .unwrap();
    assert!(
        std::fs::metadata(root.path().join("source.parquet"))
            .unwrap()
            .len()
            < 8192
    );
    let mut local = super::provider::CliLocalProviderHost::new(root.path().to_path_buf()).unwrap();
    local.policy.limits.max_payload_bytes = 8192;
    let host = seaglass_registry_model::ProviderHostCapability(std::sync::Arc::new(local));
    let error = seaglass_pipeline::provider_execution::read_source(
        &local_endpoint("source.parquet", false),
        &host,
    )
    .expect_err("compressed file cannot evade decoded expansion limit");
    assert!(matches!(
        error,
        seaglass_pipeline::executor::ExecutorError::BoundaryViolation(_)
    ));
}

#[test]
fn provider_publication_enforces_admitted_format_rows_bytes_schema_and_no_clobber() {
    use seaglass_pipeline::provider_execution::{plan_sink, write_sink_with_plan};
    use seaglass_registry_model::ProviderHostCapability;
    let root = tempfile::tempdir().unwrap();
    let host = ProviderHostCapability(std::sync::Arc::new(
        super::provider::CliLocalProviderHost::new(root.path().to_path_buf()).unwrap(),
    ));
    let endpoint = local_endpoint("out.parquet", true);
    let output = polars::df!("id" => [1_i64, 2]).unwrap();
    let plan = plan_sink(&endpoint, &host, 10, 1_000_000).unwrap();
    let mut wrong = plan.clone();
    wrong.bounds.max_rows = Some(1);
    assert!(write_sink_with_plan(&endpoint, &host, &output, &wrong).is_err());
    wrong = plan.clone();
    wrong.bounds.max_bytes = Some(1);
    assert!(write_sink_with_plan(&endpoint, &host, &output, &wrong).is_err());
    wrong = plan.clone();
    wrong.accepted_schema_columns = vec!["other".into()];
    assert!(write_sink_with_plan(&endpoint, &host, &output, &wrong).is_err());
    wrong = plan.clone();
    wrong.format = seaglass_registry_model::SharedSinkFormat::Csv;
    assert!(write_sink_with_plan(&endpoint, &host, &output, &wrong).is_err());
    wrong = plan.clone();
    wrong.allow_overwrite = true;
    assert!(write_sink_with_plan(&endpoint, &host, &output, &wrong).is_err());
    let other_endpoint = local_endpoint("different.parquet", true);
    assert!(
        write_sink_with_plan(&other_endpoint, &host, &output, &plan).is_err(),
        "admission for one endpoint cannot authorize another",
    );
    assert!(!root.path().join("different.parquet").exists());
    assert!(
        !root.path().join("out.parquet").exists(),
        "denied plans must not publish"
    );
}

#[derive(Clone, Copy, Debug)]
enum ReceiptCorruption {
    SourceParameters,
    SinkParameters,
    SinkPublishedHash,
    MissingPublishedHash,
    WrongSubmittedHash,
}

#[derive(Debug)]
struct CorruptReceiptHost {
    inner: super::provider::CliLocalProviderHost,
    corruption: ReceiptCorruption,
}

impl seaglass_registry_model::ProviderEndpointRegistry for CorruptReceiptHost {
    fn resolve_source_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        self.inner.resolve_source_endpoint(provider, endpoint)
    }
    fn resolve_sink_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        self.inner.resolve_sink_endpoint(provider, endpoint)
    }
    fn resolve_transform_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        self.inner.resolve_transform_endpoint(provider, endpoint)
    }
}

impl seaglass_registry_model::ProviderEndpointDispatcher for CorruptReceiptHost {
    fn source(
        &self,
        request: seaglass_registry_model::SourceRequest,
    ) -> Result<
        seaglass_registry_model::SourceResponse,
        seaglass_registry_model::ProviderDispatchError,
    > {
        let mut response = self.inner.source(request)?;
        if matches!(self.corruption, ReceiptCorruption::SourceParameters) {
            response.receipt.params_hash = "0".repeat(64);
        }
        Ok(response)
    }
    fn sink(
        &self,
        request: seaglass_registry_model::SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, seaglass_registry_model::ProviderDispatchError>
    {
        let mut response = self.inner.sink(request)?;
        match self.corruption {
            ReceiptCorruption::SinkParameters => response.receipt.params_hash = "0".repeat(64),
            ReceiptCorruption::SinkPublishedHash => {
                response.receipt.output_data_hash = Some("0".repeat(64));
            }
            ReceiptCorruption::MissingPublishedHash => response.receipt.output_data_hash = None,
            ReceiptCorruption::WrongSubmittedHash => {
                response.receipt.input_data_hash = Some("incorrect".into());
            }
            ReceiptCorruption::SourceParameters => unreachable!("source fault on sink path"),
        }
        Ok(response)
    }
    fn transform(
        &self,
        request: seaglass_registry_model::TransformRequest,
    ) -> Result<
        seaglass_registry_model::TransformResponse,
        seaglass_registry_model::ProviderDispatchError,
    > {
        self.inner.transform(request)
    }
}

impl seaglass_registry_model::ProviderEndpointHost for CorruptReceiptHost {
    fn endpoint_policy(&self) -> seaglass_registry_model::ProviderEndpointPolicy {
        self.inner.endpoint_policy()
    }
    fn endpoint_policy_for_provider(
        &self,
        provider: &str,
    ) -> seaglass_registry_model::ProviderEndpointPolicy {
        self.inner.endpoint_policy_for_provider(provider)
    }
    fn validate_transform_invocation(
        &self,
        endpoint: &seaglass_kernel::pipeline::ProviderEndpointSpec,
        params: &std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
    ) -> Result<(), seaglass_registry_model::ProviderHostError> {
        self.inner.validate_transform_invocation(endpoint, params)
    }
    fn preferred_data_plane_format(
        &self,
        provider: &str,
    ) -> seaglass_registry_model::DataPlaneFormat {
        self.inner.preferred_data_plane_format(provider)
    }
    fn stream_host(&self) -> Option<&dyn seaglass_registry_model::ProviderEndpointStreamHost> {
        None
    }

    fn validate_source_invocation(
        &self,
        endpoint: &seaglass_kernel::pipeline::ProviderEndpointSpec,
        params: &std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
    ) -> Result<(), seaglass_registry_model::ProviderHostError> {
        self.inner.validate_source_invocation(endpoint, params)
    }
    fn sink_facts(
        &self,
        endpoint: &seaglass_kernel::pipeline::ProviderEndpointSpec,
        max_rows: u64,
        max_bytes: u64,
    ) -> Result<
        seaglass_registry_model::SharedSinkPolicyFacts,
        seaglass_registry_model::ProviderHostError,
    > {
        self.inner.sink_facts(endpoint, max_rows, max_bytes)
    }
}

#[test]
fn provider_sink_rejects_receipts_unbound_to_parameters_or_published_bytes() {
    use seaglass_pipeline::provider_execution::{plan_sink, write_sink_with_plan};
    use seaglass_registry_model::ProviderHostCapability;
    let output = polars::df!("id" => [1_i64]).unwrap();
    for corruption in [
        ReceiptCorruption::MissingPublishedHash,
        ReceiptCorruption::WrongSubmittedHash,
        ReceiptCorruption::SinkParameters,
        ReceiptCorruption::SinkPublishedHash,
    ] {
        let root = tempfile::tempdir().unwrap();
        let host = ProviderHostCapability(std::sync::Arc::new(CorruptReceiptHost {
            inner: super::provider::CliLocalProviderHost::new(root.path().to_path_buf()).unwrap(),
            corruption,
        }));
        let endpoint = local_endpoint("out.parquet", true);
        let plan = plan_sink(&endpoint, &host, 10, 1_000_000).unwrap();
        let error = write_sink_with_plan(&endpoint, &host, &output, &plan)
            .expect_err("untrustworthy sink receipt must not count as success");
        assert!(
            matches!(
                error,
                seaglass_pipeline::executor::ExecutorError::BoundaryViolation(_)
            ),
            "{corruption:?}: {error}"
        );
    }
}

#[test]
fn provider_source_rejects_receipt_for_other_endpoint_parameters() {
    let root = tempfile::tempdir().unwrap();
    let mut frame = polars::df!("id" => [7_i64]).unwrap();
    let file = std::fs::File::create(root.path().join("source.parquet")).unwrap();
    polars::prelude::ParquetWriter::new(file)
        .with_compression(polars::prelude::ParquetCompression::Snappy)
        .finish(&mut frame)
        .unwrap();
    let host =
        seaglass_registry_model::ProviderHostCapability(std::sync::Arc::new(CorruptReceiptHost {
            inner: super::provider::CliLocalProviderHost::new(root.path().to_path_buf()).unwrap(),
            corruption: ReceiptCorruption::SourceParameters,
        }));
    let error = seaglass_pipeline::provider_execution::read_source(
        &local_endpoint("source.parquet", false),
        &host,
    )
    .expect_err("source receipt for different parameters must not bind the audit artifact");
    assert!(matches!(
        error,
        seaglass_pipeline::executor::ExecutorError::BoundaryViolation(_)
    ));
}
