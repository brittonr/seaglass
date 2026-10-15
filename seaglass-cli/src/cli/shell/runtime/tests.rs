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
    assert!(
        error
            .to_string()
            .contains("--audit-receipt requires explicit --execution-timestamp")
    );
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
