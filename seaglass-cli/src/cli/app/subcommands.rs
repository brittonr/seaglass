pub(super) fn validate() -> clap::Command {
    clap::Command::new("validate")
        .about("Validate pipeline configuration files")
        .arg(
            clap::Arg::new("pipeline")
                .short('p')
                .long("pipeline")
                .value_name("FILE")
                .help("Pipeline definition file (.ncl, .json, .sg, .pr, .prb) [required]")
                .required(true),
        )
        .arg(
            clap::Arg::new("lib-path")
                .long("lib-path")
                .value_name("DIR")
                .help("Directory for Nickel import resolution (repeatable; SEAGLASS_LIB_PATH adds colon-separated directories)")
                .action(clap::ArgAction::Append),
        )
        .arg(
            clap::Arg::new("verbose")
                .short('v')
                .long("verbose")
                .help("Enable verbose output")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            clap::Arg::new("debug")
                .short('d')
                .long("debug")
                .help("Enable debug mode with detailed execution information")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit a JSON validation summary on success instead of the text report")
                .action(clap::ArgAction::SetTrue),
        )
}

pub(super) fn list() -> clap::Command {
    clap::Command::new("list-transformations")
        .visible_aliases(["list", "ls"])
        .about("List all available transformations with descriptions")
        .long_about(
            "List all available transformations grouped by category.\n\n\
             Shows transformation names, descriptions, and required/optional parameters.\n\n\
             Examples:\n  \
             seaglass-cli list-transformations\n  \
             seaglass-cli list\n  \
             seaglass-cli list-transformations --json\n  \
             seaglass-cli list-transformations date      # names or descriptions containing 'date'",
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit JSON objects instead of the grouped text listing")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            clap::Arg::new("filter")
                .help("Show only transformations whose name or description contains this text (case-insensitive)")
                .value_name("TEXT"),
        )
}

pub(super) fn sql_functions() -> clap::Command {
    clap::Command::new("list-sql-functions")
        .visible_alias("sql-functions")
        .about("List the SQL function catalog for SqlQuery and validation expressions")
        .long_about(
            "List SQL functions with their argument counts and descriptions, sorted by name.\n\n\
             The catalog is the one SQL autocomplete uses; a few entries run only in specific\n\
             adapters, and the engine refuses those with a message naming the function.\n\
             docs/sql-capability-inventory.md describes exact semantics.\n\n\
             Examples:\n  \
             seaglass-cli list-sql-functions\n  \
             seaglass-cli list-sql-functions date      # names or descriptions containing 'date'
  seaglass-cli list-sql-functions --json    # machine-readable catalog",
        )
        .arg(
            clap::Arg::new("filter")
                .help("Show only functions whose name or description contains this text (case-insensitive)")
                .value_name("TEXT"),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit JSON objects instead of the aligned table")
                .action(clap::ArgAction::SetTrue),
        )
}

pub(super) fn contracts() -> clap::Command {
    clap::Command::new("contracts")
        .about("Show parameter contracts for registered transformations")
        .long_about(
            "Display the expected parameters for each transformation type.\n\n\
             With --nickel, outputs a Nickel record of contracts keyed by transformation type.\n\
             With a transformation name, shows just that transformation's contract.\n\
             Apply a contract to a transformation record to check its params where the\n\
             record is written, as in\n\
             `{ \"type\" = \"Round\", column = \"price\", params = { decimals = \"1\" } } | C.Round`.\n\n\
             Examples:\n  \
             seaglass-cli contracts                    # Show all params (human-readable)\n  \
             seaglass-cli contracts RegexReplace       # Show one transformation\n  \
             seaglass-cli contracts --nickel           # Output as Nickel contract file\n  \
             seaglass-cli contracts --nickel > transformation_contracts.ncl   # Save, then import\n  \
             seaglass-cli contracts --json             # Machine-readable parameter contracts\n  \
             seaglass-cli contracts Round --json       # One machine-readable contract",
        )
        .arg(
            clap::Arg::new("transformation")
                .help("Transformation type name (e.g., RegexReplace)")
                .index(1),
        )
        .arg(
            clap::Arg::new("nickel")
                .long("nickel")
                .help("Output as a Nickel contract record (machine-readable)")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit parameter contracts as JSON")
                .action(clap::ArgAction::SetTrue),
        )
}

pub(super) fn schema() -> clap::Command {
    clap::Command::new("schema-discovery")
        .about("Query schema/type discovery catalog metadata")
        .long_about(
            "Query a schema/type discovery catalog without executing pipelines, loading artifacts, \
             querying connectors, inspecting credentials, or scheduling remote work.\n\n\
             Catalog input may be JSON (.json), Preserves text (.pr), or canonical packed \
             Preserves (.prb). Reports remain deterministic JSON. Exactly one query selector is \
             required. Schema selectors read a DiscoveryTableSchema JSON file. Other selectors \
             match catalog string fields.\n\n\
             Examples:\n  \
             seaglass-cli schema-discovery --catalog catalog.json --input-schema input-schema.json\n  \
             seaglass-cli schema-discovery --catalog catalog.pr --validation-report-type quality-report\n  \
             seaglass-cli schema-discovery --catalog catalog.prb --pipeline-artifact-fingerprint blake3:pipeline",
        )
        .arg(
            clap::Arg::new("catalog")
                .long("catalog")
                .value_name("FILE")
                .help("SchemaTypeDiscoveryCatalog file (.json, .pr, or .prb)")
                .required(true),
        )
        .arg(
            clap::Arg::new("input-schema")
                .long("input-schema")
                .value_name("FILE")
                .help("DiscoveryTableSchema JSON file for transformation compatibility search"),
        )
        .arg(
            clap::Arg::new("output-schema")
                .long("output-schema")
                .value_name("FILE")
                .help("DiscoveryTableSchema JSON file for produced artifact search"),
        )
        .arg(
            clap::Arg::new("validation-report-type")
                .long("validation-report-type")
                .value_name("TYPE")
                .help("Validation report type to match in produced artifacts"),
        )
        .arg(
            clap::Arg::new("validation-target-type")
                .long("validation-target-type")
                .value_name("TYPE")
                .help("Validation target type to match in validation rules"),
        )
        .arg(
            clap::Arg::new("pipeline-artifact-fingerprint")
                .long("pipeline-artifact-fingerprint")
                .value_name("FINGERPRINT")
                .help("Pipeline artifact fingerprint to match in transcript examples"),
        )
}

pub(super) fn new() -> clap::Command {
    clap::Command::new("new")
        .about("Generate a starter pipeline from a template")
        .long_about(
            "Generate a new Nickel pipeline file from a built-in template.\n\n\
             Templates include the Seaglass stdlib for composable transformations.\n\n\
             Available templates:\n  \
             basic         - Minimal pipeline with one node\n  \
             composed      - Reusable node templates with stdlib imports\n  \
             parameterized - Generate nodes from a column list\n\n\
             Examples:\n  \
             seaglass-cli new --template composed --output pipeline.ncl\n  \
             seaglass-cli new --template parameterized --output cleanup.ncl\n  \
             seaglass-cli new   (creates pipeline.ncl with basic template)\n  \
             seaglass-cli new --template basic --output pipeline.ncl --json\n\n\
             The output must end in .ncl: the template is a Nickel document, and 'new' does not\n\
             write other formats (use 'convert' after generating).",
        )
        .arg(
            clap::Arg::new("template")
                .long("template")
                .short('t')
                .value_name("NAME")
                .help("Template: basic (default), composed, or parameterized"),
        )
        .arg(
            clap::Arg::new("output")
                .long("output")
                .short('o')
                .value_name("FILE")
                .help("Nickel output file path (default: pipeline.ncl); use convert for other formats"),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit a JSON summary instead of the created-file message")
                .action(clap::ArgAction::SetTrue),
        )
}

pub(super) fn convert() -> clap::Command {
    let formats = seaglass_pipeline_io::pipeline_format::PipelineFormat::all_extensions_csv();
    debug_assert_ne!(formats, "");
    let cmd = clap::Command::new("convert")
        .about(format!("Convert pipeline between formats ({formats})"))
        .long_about(format!(
            "Convert a pipeline file from one format to another.\n\n\
             Supported file extensions: {formats}\n\n\
             Use '-' for stdin/stdout (requires --from/--to).\n\n\
             Examples:\n  \
             seaglass-cli convert pipeline.ncl pipeline.json  # Nickel → JSON\n  \
             seaglass-cli convert pipeline.json pipeline.sg   # JSON → Automerge\n  \
             seaglass-cli convert pipeline.sg pipeline.ncl    # Automerge → Nickel\n  \
             seaglass-cli convert pipeline.pr pipeline.prb    # Preserves text → binary\n  \
             cat p.ncl | seaglass-cli convert - - --from ncl --to json   # stdin → stdout\n  \
             seaglass-cli convert pipeline.ncl - --to json    # file → stdout\n  \
             seaglass-cli convert pipeline.ncl pipeline.json --json\n\n\
             A file path's extension chooses its format: a --from/--to value that names a\n\
             different format is refused (drop it or rename the path); unknown extensions are\n\
             allowed when --to or --from supplies the format. An existing output file is\n\
             refused; pass --overwrite to replace it.",
        ))
        .arg(
            clap::Arg::new("input")
                .help("Input pipeline file (use '-' for stdin)")
                .index(1)
                .required(true),
        )
        .arg(
            clap::Arg::new("output")
                .help("Output pipeline file (use '-' for stdout)")
                .index(2)
                .required(true),
        )
        .arg(
            clap::Arg::new("from")
                .long("from")
                .value_name("FORMAT")
                .help("Input format name or extension without '.' (required for stdin)")
                .required(false),
        )
        .arg(
            clap::Arg::new("to")
                .long("to")
                .value_name("FORMAT")
                .help("Output format name or extension without '.' (required for stdout)")
                .required(false),
        )
        .arg(
            clap::Arg::new("lib-path")
                .long("lib-path")
                .value_name("DIR")
                .help("Directory for Nickel import resolution (repeatable; SEAGLASS_LIB_PATH adds colon-separated directories)")
                .action(clap::ArgAction::Append),
        )
        .arg(
            clap::Arg::new("overwrite")
                .long("overwrite")
                .help("Permit atomic replacement of an existing output file")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit a JSON conversion summary (to stderr when output is stdout)")
                .action(clap::ArgAction::SetTrue),
        );
    debug_assert_eq!(cmd.get_name(), "convert");
    cmd
}

pub(super) fn generate() -> clap::Command {
    clap::Command::new("generate-data")
        .about("Generate bounded deterministic synthetic input data")
        .long_about(
            "Generate deterministic CSV input rows from a bounded Seaglass pipeline/schema contract.\n\n\
             Exactly one of --pipeline or --schema is required. Pipeline generation enforces enabled,\n\
             non-skip validation rules in the supported conjunction subset (numeric bounds, string equality/IN,\n\
             IS NOT NULL); unsupported or contradictory rules fail before output is published.\n\
             --schema generates from an explicit SyntheticDatasetSpec without pipeline validation.\n\
             No full SQL solving, joins, aggregates, or distributed generation.",
        )
        .arg(
            clap::Arg::new("pipeline")
                .long("pipeline")
                .short('p')
                .value_name("FILE")
                .help("Pipeline file whose supported enabled, non-skip validation rules generated rows must satisfy"),
        )
        .arg(
            clap::Arg::new("schema")
                .long("schema")
                .value_name("FILE")
                .help("SyntheticDatasetSpec JSON file"),
        )
        .arg(
            clap::Arg::new("lib-path")
                .long("lib-path")
                .value_name("DIR")
                .help("Directory for Nickel import resolution when --pipeline is .ncl (repeatable; SEAGLASS_LIB_PATH adds colon-separated directories)")
                .action(clap::ArgAction::Append),
        )
        .arg(
            clap::Arg::new("rows")
                .long("rows")
                .value_name("N")
                .help("Number of rows to generate (default: 10)"),
        )
        .arg(
            clap::Arg::new("seed")
                .long("seed")
                .value_name("N")
                .help("Deterministic seed (default: 0)"),
        )
        .arg(
            clap::Arg::new("mode")
                .long("mode")
                .value_name("MODE")
                .help("Generation mode: valid, edge, or invalid (default: valid)"),
        )
        .arg(
            clap::Arg::new("out")
                .long("out")
                .short('o')
                .value_name("CSV")
                .help("Output CSV path")
                .required(true),
        )
        .arg(
            clap::Arg::new("summary-json")
                .long("summary-json")
                .value_name("FILE")
                .help("Write machine-readable JSON summary to a path distinct from --out"),
        )
        .arg(
            clap::Arg::new("overwrite")
                .long("overwrite")
                .help("Permit replacing an existing --out or --summary-json file")
                .action(clap::ArgAction::SetTrue),
        )
}

pub(super) fn process_ports() -> clap::Command {
    clap::Command::new("process-ports")
        .about("Discover or inspect out-of-process provider ports and run dry-run live preview")
        .long_about(
            "Discover host-authorized *.process-port.{json,ncl} descriptors with live BLAKE3\n\
             attestation status, or handshake one or more host-authorized process-port configs,\n\
             report provider manifests, concrete TableSchema autocomplete columns, and optionally\n\
             run a dry-run Studio live preview with cell-pinned diagnostics, provenance, and\n\
             streaming telemetry.\n\n\
             Examples:\n  \
             seaglass-cli process-ports --discover ./ports --json\n  \
             seaglass-cli process-ports --provider-port port.json --json\n  \
             seaglass-cli process-ports --provider-port port.json -p pipeline.ncl --max-rows 50 --json",
        )
        .arg(
            clap::Arg::new("provider-port")
                .long("provider-port")
                .value_name("FILE")
                .help("Host-authorized process-port config file (repeatable)")
                .action(clap::ArgAction::Append),
        )
        .arg(
            clap::Arg::new("discover")
                .long("discover")
                .value_name("DIR")
                .help("Host-authorized directory to scan for *.process-port.{json,ncl} descriptors and live BLAKE3 attestation status (repeatable)")
                .action(clap::ArgAction::Append),
        )
        .arg(
            clap::Arg::new("pipeline")
                .short('p')
                .long("pipeline")
                .value_name("FILE")
                .help("Optional pipeline file (.ncl, .json, .sg) to evaluate in dry-run live preview mode"),
        )
        .arg(
            clap::Arg::new("lib-path")
                .long("lib-path")
                .value_name("DIR")
                .help("Directory for Nickel import resolution (repeatable)")
                .action(clap::ArgAction::Append),
        )
        .arg(
            clap::Arg::new("max-rows")
                .long("max-rows")
                .value_name("ROWS")
                .help("Maximum rows included in the live preview output (default: 100)"),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit machine-readable JSON catalog and preview output")
                .action(clap::ArgAction::SetTrue),
        )
}

pub(super) fn tui() -> clap::Command {
    clap::Command::new("tui")
        .about("Launch the instant terminal table explorer for CSV, Parquet, JSON, or Arrow IPC")
        .long_about(
            "Inspect CSV, Parquet, JSON/NDJSON, or Arrow IPC files in a zero-dependency\n\
             terminal table explorer with live filtering, column stats, and cell-pinned\n\
             diagnostics. Pass --snapshot to render one deterministic frame and exit 0.\n\n\
             Examples:\n  \
             seaglass-cli tui data.csv\n  \
             seaglass-cli tui data.parquet --filter region=US --max-rows 200 --snapshot",
        )
        .arg(
            clap::Arg::new("input")
                .help("Input tabular file (.csv, .tsv, .parquet, .json, .ndjson, .arrow, .ipc)")
                .index(1)
                .required(true),
        )
        .arg(
            clap::Arg::new("filter")
                .long("filter")
                .value_name("EXPR")
                .help("Initial substring or column=value filter expression"),
        )
        .arg(
            clap::Arg::new("max-rows")
                .long("max-rows")
                .value_name("N")
                .help("Maximum rows loaded into the explorer viewport (default: 500)"),
        )
        .arg(
            clap::Arg::new("snapshot")
                .long("snapshot")
                .help("Render a single deterministic plain-text frame to stdout and exit 0")
                .action(clap::ArgAction::SetTrue),
        )
}

pub(super) fn connections() -> clap::Command {
    clap::Command::new("connections")
        .about("List built-in lakehouse connectors and external process-port capabilities")
        .long_about(
            "Report the unified capability-checked catalog of built-in connectors\n\
             (local-file, duckdb, sqlite, postgres, mysql, s3, http-webhook) alongside\n\
             any host-authorized external process ports.\n\n\
             Examples:\n  \
             seaglass-cli connections\n  \
             seaglass-cli connections --json\n  \
             seaglass-cli connections --discover ./ports --json",
        )
        .arg(
            clap::Arg::new("provider-port")
                .long("provider-port")
                .value_name("FILE")
                .help("Host-authorized process-port config file to attach (repeatable)")
                .action(clap::ArgAction::Append),
        )
        .arg(
            clap::Arg::new("discover")
                .long("discover")
                .value_name("DIR")
                .help("Host-authorized directory to scan for *.process-port.{json,ncl} descriptors (repeatable)")
                .action(clap::ArgAction::Append),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit machine-readable JSON connector catalog")
                .action(clap::ArgAction::SetTrue),
        )
}

pub(super) fn compile() -> clap::Command {
    clap::Command::new("compile")
        .about("Compile a pipeline into a deterministic BLAKE3-sealed bundle or verify a bundle")
        .long_about(
            "Compile a Nickel (.ncl) pipeline into a reproducible, content-addressed bundle\n\
             directory containing pipeline.ncl, plan.canonical.json, and manifest.json\n\
             sealed with bundle_digest_b3. Pass --verify <DIR> to re-hash and verify\n\
             fail-closed against any tampering, missing file, symlink, or path traversal.\n\n\
             Examples:\n  \
             seaglass-cli compile pipeline.ncl --out ./dist/bundle\n  \
             seaglass-cli compile --verify ./dist/bundle --json",
        )
        .arg(
            clap::Arg::new("pipeline")
                .help("Pipeline definition file (.ncl) to compile")
                .index(1),
        )
        .arg(
            clap::Arg::new("out")
                .long("out")
                .short('o')
                .value_name("DIR")
                .help("Output directory for the compiled pipeline bundle"),
        )
        .arg(
            clap::Arg::new("verify")
                .long("verify")
                .value_name("DIR")
                .help("Verify an existing compiled bundle directory fail-closed"),
        )
        .arg(
            clap::Arg::new("lib-path")
                .long("lib-path")
                .value_name("DIR")
                .help("Directory for Nickel import resolution (repeatable)")
                .action(clap::ArgAction::Append),
        )
        .arg(
            clap::Arg::new("overwrite")
                .long("overwrite")
                .help("Permit replacing files inside an existing non-empty --out directory")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit machine-readable JSON compile or verify report")
                .action(clap::ArgAction::SetTrue),
        )
}

pub(super) fn diff() -> clap::Command {
    clap::Command::new("diff")
        .about("Compare two tabular files for schema drift and row/cell mutations")
        .long_about(
            "Compute a deterministic semantic table diff between two CSV, TSV, JSON,\n\
             NDJSON, Parquet, or Arrow IPC files. Raw cell values are redacted by default\n\
             unless --show-values is supplied. Pass --fail-on-diff to exit with code 2\n\
             when drift is detected.\n\n\
             Examples:\n  \
             seaglass-cli diff left.csv right.csv --key id\n  \
             seaglass-cli diff left.parquet right.parquet --json --receipt diff.receipt.json --fail-on-diff",
        )
        .arg(
            clap::Arg::new("left")
                .help("Left (baseline) tabular file")
                .index(1)
                .required(true),
        )
        .arg(
            clap::Arg::new("right")
                .help("Right (candidate) tabular file")
                .index(2)
                .required(true),
        )
        .arg(
            clap::Arg::new("key")
                .long("key")
                .value_name("COL")
                .help("Primary key column name for row alignment (repeatable)")
                .action(clap::ArgAction::Append),
        )
        .arg(
            clap::Arg::new("json")
                .long("json")
                .help("Emit canonical seaglass.table-diff.v1 JSON report to stdout")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            clap::Arg::new("receipt")
                .long("receipt")
                .value_name("FILE")
                .help("Write the BLAKE3-sealed seaglass.table-diff.v1 JSON receipt to FILE"),
        )
        .arg(
            clap::Arg::new("show-values")
                .long("show-values")
                .help("Include bounded raw cell previews in sample changes (redacted by default)")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            clap::Arg::new("fail-on-diff")
                .long("fail-on-diff")
                .help("Exit with code 2 when any schema or row drift is detected")
                .action(clap::ArgAction::SetTrue),
        )
}
