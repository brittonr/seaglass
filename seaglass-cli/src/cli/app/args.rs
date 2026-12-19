pub(super) fn main() -> Vec<clap::Arg> {
    vec![
        clap::Arg::new("pipeline")
            .short('p')
            .long("pipeline")
            .value_name("FILE")
            .help("Pipeline definition file (.ncl, .json, .sg, .pr, .prb)")
            .required(false),
        clap::Arg::new("lib-path")
            .long("lib-path")
            .value_name("DIR")
            .help("Directory for Nickel import resolution (repeatable; SEAGLASS_LIB_PATH adds colon-separated directories)")
            .action(clap::ArgAction::Append),
        clap::Arg::new("skip-unchanged")
            .long("skip-unchanged")
            .help("Skip nodes whose inputs are unchanged since an earlier run in the same session; a fresh CLI run has no prior state to skip")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("enable-type-inference")
            .long("enable-type-inference")
            .help("Enable automatic type inference and conversion")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("dry-run")
            .long("dry-run")
            .help("Plan the run without executing transformations or saving output")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("show-data-preview")
            .long("show-data-preview")
            .help("Print a redacted row preview, which requires an executed run (not --dry-run)")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("profile")
            .long("profile")
            .help("Print per-column statistics after pipeline execution")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("validate-contracts")
            .long("validate-contracts")
            .help("Validate transformation parameters against registry contracts")
            .action(clap::ArgAction::SetTrue),
    ]
}

pub(super) fn io() -> Vec<clap::Arg> {
    let mut args = io_sources_and_ports();
    args.extend(io_artifacts());
    args
}

fn io_sources_and_ports() -> Vec<clap::Arg> {
    vec![
        clap::Arg::new("input")
            .short('i')
            .long("input")
            .value_name("FILE")
            .help("Input data file (overrides pipeline setting)")
            .required(false),
        clap::Arg::new("output")
            .short('o')
            .long("output")
            .value_name("FILE")
            .help("Output file path (overrides pipeline setting)")
            .required(false),
        clap::Arg::new("provider-root")
            .long("provider-root")
            .value_name("DIRECTORY")
            .help("Authorize local-file provider endpoints (seaglass-local-file read_local_artifact/write_local_artifact) under this existing directory; plain io paths do not use it")
            .required(false),
        clap::Arg::new("provider-port")
            .long("provider-port")
            .value_name("FILE")
            .help("Authorize an out-of-process provider port from a host-supplied JSON config file (seaglass.process-port-host.v1; repeatable; mutually exclusive with --provider-root)")
            .action(clap::ArgAction::Append)
            .required(false),
        clap::Arg::new("rules")
            .long("rules")
            .value_name("FILE")
            .help("Unsupported: author validation rules on the pipeline nodes instead of passing a file")
            .required(false),
        clap::Arg::new("mapping")
            .long("mapping")
            .value_name("FILE")
            .help("Unsupported: this CLI cannot apply mapping documents (the Mapping transformation is not available)")
            .required(false),
    ]
}

fn io_artifacts() -> Vec<clap::Arg> {
    vec![
        clap::Arg::new("save-sg")
            .long("save-sg")
            .value_name("FILE")
            .help("Save pipeline as Automerge .sg binary after execution (also written during --dry-run, and after a failed run); --input/--output overrides are recorded")
            .required(false),
        clap::Arg::new("log-file")
            .short('l')
            .long("log-file")
            .value_name("FILE")
            .help("Write CLI logs (including validation failures) to this file")
            .required(false),
        clap::Arg::new("validation-report")
            .long("validation-report")
            .value_name("FILE")
            .help("Write validation failures in key-value format to this file")
            .required(false),
        clap::Arg::new("validation-csv")
            .long("validation-csv")
            .value_name("FILE")
            .help("Export validation failures as CSV for analysis")
            .required(false),
        clap::Arg::new("audit-receipt")
            .long("audit-receipt")
            .value_name("FILE")
            .help("Write the execution audit receipt as pretty JSON")
            .required(false),
        clap::Arg::new("rejected-output")
            .long("rejected-output")
            .value_name("FILE")
            .help("Write every row that fails an enabled validation rule to this file (.csv, .json, .parquet, .arrow, .xlsx); overrides validation.rejected_output")
            .required(false),
        clap::Arg::new("on-failure")
            .long("on-failure")
            .value_name("MODE")
            .value_parser(["keep", "split"])
            .help("keep leaves failing rows in each node's output (default); split removes them before downstream work; overrides validation.on_failure")
            .required(false),
        clap::Arg::new("execution-timestamp")
            .long("execution-timestamp")
            .value_name("RFC3339")
            .help("Use an explicit semantic execution timestamp for replayable receipts")
            .required(false),
    ]
}

pub(super) fn performance() -> Vec<clap::Arg> {
    vec![
        clap::Arg::new("track-memory")
            .long("track-memory")
            .help(
                "Track and report memory usage per node (source-bounded streaming keeps no per-node frames, so it is downgraded)",
            )
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("enable-memory-budget")
            .long("enable-memory-budget")
            .help("Enable memory budget management for result sharing")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("memory-budget-mb")
            .long("memory-budget-mb")
            .value_name("MB")
            .help("Set memory budget in MB (default: 512MB for WASM, 2GB for native)")
            .required(false),
        clap::Arg::new("max-output-rows")
            .long("max-output-rows")
            .value_name("ROWS")
            .help("Maximum output rows (positive) the execution sink admits before failing closed (default: 1,000,000)")
            .required(false),
        clap::Arg::new("overwrite")
            .long("overwrite")
            .help("Permit atomic replacement of an existing output file (refused with --enable-streaming)")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("no-lazy")
            .long("no-lazy")
            .help("Disable fully lazy execution (use old slow mode with collection at every node)")
            .long_help("WARNING: This uses the OLD SLOW execution mode that collects DataFrames at every node.\n\
                        Only use this if you need intermediate results or have compatibility issues.\n\
                        The new lazy mode is 10-100x faster for large datasets.")
            .action(clap::ArgAction::SetTrue),
    ]
}

pub(super) fn cache() -> Vec<clap::Arg> {
    vec![
        clap::Arg::new("enable-cache")
            .long("enable-cache")
            .help("Enable disk caching of transformation results")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("cache-dir")
            .long("cache-dir")
            .value_name("DIR")
            .help("Directory for cache files (default: .seaglass_cache)")
            .required(false),
    ]
}

pub(super) fn streaming() -> Vec<clap::Arg> {
    vec![
        clap::Arg::new("enable-streaming")
            .long("enable-streaming")
            .help("Enable streaming mode for large files")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("streaming-chunk-size")
            .long("streaming-chunk-size")
            .value_name("ROWS")
            .help("Number of rows to process per chunk in streaming mode (default: 10000)")
            .required(false),
        clap::Arg::new("streaming-threshold-mb")
            .long("streaming-threshold-mb")
            .value_name("MB")
            .help("Auto-enable streaming for files larger than this (default: 100MB)")
            .required(false),
    ]
}

pub(super) fn parallel() -> Vec<clap::Arg> {
    vec![
        clap::Arg::new("enable-parallel")
            .long("enable-parallel")
            .help("Enable parallel node execution")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("parallel-threads")
            .long("parallel-threads")
            .value_name("NUM")
            .help("Maximum number of parallel threads (default: number of CPU cores)")
            .required(false),
    ]
}

pub(super) fn debug() -> Vec<clap::Arg> {
    vec![
        clap::Arg::new("verbose")
            .short('v')
            .long("verbose")
            .help("Enable verbose output")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("debug")
            .short('d')
            .long("debug")
            .help("Enable debug mode with detailed execution information")
            .action(clap::ArgAction::SetTrue),
    ]
}
