pub(crate) fn create() -> clap::Command {
    let app = clap::Command::new("seaglass-run")
        .version("0.1.0")
        .about("Headless pipeline runner for Seaglass")
        .long_about(long_about());
    add_execution_args(add_artifact_args(add_io_args(app)))
}

fn long_about() -> &'static str {
    concat!(
        "seaglass-run - Execute Seaglass pipelines headlessly for CI/batch automation\n\n",
        "Runs a pipeline file (.ncl authored, .json/.sg compatibility) and writes\n",
        "the output data file. Optionally produces a machine-readable JSON report.\n\n",
        "SUPPORTED SURFACE:\n",
        "  - productized controls: --pipeline, --input, --output, --lib-path, --report-json, --audit-receipt, --enable-cache, --cache-dir, --execution-timestamp, --enable-streaming, --no-lazy, --verbose\n",
        "  - compatibility-only controls stay on seaglass-cli: --skip-unchanged, --enable-type-inference, --dry-run, --show-data-preview, --profile, --validate-contracts, --track-memory, --enable-memory-budget, --memory-budget-mb, --enable-parallel, --parallel-threads, --streaming-chunk-size, --streaming-threshold-mb\n\n",
        "EXIT CODES:\n    ",
        "0 - Success\n    ",
        "1 - General error (I/O, report write failure)\n    ",
        "2 - Missing file (pipeline or input file not found)\n    ",
        "3 - Invalid configuration (syntax, arguments, unsupported format)\n    ",
        "4 - Execution/runtime failure",
    )
}

fn add_io_args(app: clap::Command) -> clap::Command {
    app.arg(
        clap::Arg::new("pipeline")
            .short('p')
            .long("pipeline")
            .value_name("FILE")
            .help("Pipeline file (.ncl, .json, or .sg)")
            .required(true),
    )
    .arg(
        clap::Arg::new("input")
            .short('i')
            .long("input")
            .value_name("FILE")
            .help("Input data file (overrides pipeline setting)"),
    )
    .arg(
        clap::Arg::new("output")
            .short('o')
            .long("output")
            .value_name("FILE")
            .help("Output file path (overrides pipeline path, not data format)"),
    )
}

fn add_artifact_args(app: clap::Command) -> clap::Command {
    app.arg(
        clap::Arg::new("lib-path")
            .long("lib-path")
            .value_name("DIR")
            .help("Nickel import directory (repeatable)")
            .action(clap::ArgAction::Append),
    )
    .arg(
        clap::Arg::new("report-json")
            .long("report-json")
            .value_name("PATH")
            .help("Write JSON report to PATH (use '-' for stdout)"),
    )
    .arg(
        clap::Arg::new("audit-receipt")
            .long("audit-receipt")
            .value_name("PATH")
            .help("Write execution success or failure audit receipt to PATH"),
    )
}

fn add_execution_args(app: clap::Command) -> clap::Command {
    app.arg(
        clap::Arg::new("enable-cache")
            .long("enable-cache")
            .help("Enable disk caching")
            .action(clap::ArgAction::SetTrue),
    )
    .arg(
        clap::Arg::new("cache-dir")
            .long("cache-dir")
            .value_name("DIR")
            .help("Directory for cache files (default: .seaglass_cache)"),
    )
    .arg(
        clap::Arg::new("execution-timestamp")
            .long("execution-timestamp")
            .value_name("RFC3339")
            .help("Use an explicit semantic execution timestamp for replayable receipts"),
    )
    .arg(
        clap::Arg::new("enable-streaming")
            .long("enable-streaming")
            .help("Enable streaming mode for large files")
            .action(clap::ArgAction::SetTrue),
    )
    .arg(
        clap::Arg::new("overwrite")
            .long("overwrite")
            .help("Permit atomic replacement of an existing output file")
            .action(clap::ArgAction::SetTrue),
    )
    .arg(
        clap::Arg::new("no-lazy")
            .long("no-lazy")
            .help("Disable fully lazy execution")
            .action(clap::ArgAction::SetTrue),
    )
    .arg(
        clap::Arg::new("max-output-rows")
            .long("max-output-rows")
            .value_name("ROWS")
            .help("Maximum output rows the execution sink admits before failing closed (default: 1,000,000)"),
    )
    .arg(
        clap::Arg::new("verbose")
            .short('v')
            .long("verbose")
            .help("Enable verbose output")
            .action(clap::ArgAction::SetTrue),
    )
}
