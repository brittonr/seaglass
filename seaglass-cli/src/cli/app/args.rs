pub(super) fn main() -> Vec<clap::Arg> {
    vec![
        clap::Arg::new("pipeline")
            .short('p')
            .long("pipeline")
            .value_name("FILE")
            .help("Pipeline definition file (.ncl)")
            .required(false),
        clap::Arg::new("lib-path")
            .long("lib-path")
            .value_name("DIR")
            .help("Directory for Nickel import resolution (repeatable)")
            .action(clap::ArgAction::Append),
        clap::Arg::new("skip-unchanged")
            .long("skip-unchanged")
            .help("Skip processing nodes where input data hasn't changed")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("enable-type-inference")
            .long("enable-type-inference")
            .help("Enable automatic type inference and conversion")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("dry-run")
            .long("dry-run")
            .help("Preview transformations without saving output")
            .action(clap::ArgAction::SetTrue),
        clap::Arg::new("show-data-preview")
            .long("show-data-preview")
            .help("Opt in to printing dry-run row previews; sensitive columns are redacted")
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
        clap::Arg::new("rules")
            .long("rules")
            .value_name("FILE")
            .help("Validation rules file (.sgr for Automerge, .json/.yaml for import)")
            .required(false),
        clap::Arg::new("mapping")
            .long("mapping")
            .value_name("FILE")
            .help("Field mapping file (.sgm for Automerge, .json for import)")
            .required(false),
        clap::Arg::new("save-sg")
            .long("save-sg")
            .value_name("FILE")
            .help("Save pipeline as Automerge .sg binary after execution")
            .required(false),
        clap::Arg::new("log-file")
            .short('l')
            .long("log-file")
            .value_name("FILE")
            .help("Log validation failures to this file")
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
            .help("Track and report memory usage per node")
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
            .help("Maximum output rows the execution sink admits before failing closed (default: 1,000,000)")
            .required(false),
        clap::Arg::new("overwrite")
            .long("overwrite")
            .help("Permit atomic replacement of an existing output file")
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
