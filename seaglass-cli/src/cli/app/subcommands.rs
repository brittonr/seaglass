pub(super) fn validate() -> clap::Command {
    clap::Command::new("validate")
        .about("Validate pipeline configuration files")
        .arg(
            clap::Arg::new("pipeline")
                .short('p')
                .long("pipeline")
                .value_name("FILE")
                .help("Pipeline definition file (.ncl) [required]")
                .required(true),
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
}

pub(super) fn list() -> clap::Command {
    clap::Command::new("list-transformations")
        .visible_aliases(["list", "ls"])
        .about("List all available transformations with descriptions")
        .long_about(
            "List all available transformations grouped by category.\n\n\
             Shows transformation names, descriptions, and required/optional parameters.\n\n\
             Examples:\n  \
             cli list-transformations\n  \
             cli list",
        )
}

pub(super) fn contracts() -> clap::Command {
    clap::Command::new("contracts")
        .about("Show parameter contracts for registered transformations")
        .long_about(
            "Display the expected parameters for each transformation type.\n\n\
             With --nickel, outputs a Nickel record suitable for use as a contract file.\n\
             With a transformation name, shows just that transformation's contract.\n\n\
             Examples:\n  \
             cli contracts                    # Show all params (human-readable)\n  \
             cli contracts RegexReplace       # Show one transformation\n  \
             cli contracts --nickel           # Output as Nickel contract file\n  \
             cli contracts --nickel > t.ncl   # Save to file",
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
             cli schema-discovery --catalog catalog.json --input-schema input-schema.json\n  \
             cli schema-discovery --catalog catalog.pr --validation-report-type quality-report\n  \
             cli schema-discovery --catalog catalog.prb --pipeline-artifact-fingerprint blake3:pipeline",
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
             cli new --template composed --output pipeline.ncl\n  \
             cli new --template parameterized --output cleanup.ncl\n  \
             cli new   (creates pipeline.ncl with basic template)",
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
                .help("Output file path (default: pipeline.ncl)"),
        )
}

pub(super) fn convert() -> clap::Command {
    clap::Command::new("convert")
        .about("Convert pipeline between formats (.ncl ↔ .json ↔ .sg)")
        .long_about(
            "Convert a pipeline file from one format to another.\n\n\
             Supported formats: .ncl (Nickel), .json (JSON), .sg (Automerge binary)\n\n\
             Use '-' for stdin/stdout (requires --from/--to).\n\n\
             Examples:\n  \
             cli convert pipeline.ncl pipeline.json  # Nickel → JSON\n  \
             cli convert pipeline.json pipeline.sg   # JSON → Automerge\n  \
             cli convert pipeline.sg pipeline.ncl    # Automerge → Nickel\n  \
             cat p.ncl | cli convert - - --from ncl --to json   # stdin → stdout\n  \
             cli convert pipeline.ncl - --to json    # file → stdout",
        )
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
                .help("Input format (ncl, json, sg). Required when using stdin.")
                .required(false),
        )
        .arg(
            clap::Arg::new("to")
                .long("to")
                .value_name("FORMAT")
                .help("Output format (ncl, json, sg). Required when using stdout.")
                .required(false),
        )
}

pub(super) fn generate() -> clap::Command {
    clap::Command::new("generate-data")
        .about("Generate bounded deterministic synthetic input data")
        .long_about(
            "Generate deterministic CSV input rows from a bounded Seaglass pipeline/schema contract.\n\n\
             Exactly one of --pipeline or --schema is required. The v1 subset supports primitive\n\
             columns, simple numeric ranges, enum constraints, nullability, edge/invalid demo rows,\n\
             and machine-readable summary output. It does not claim SQL solving, joins, aggregates,\n\
             distributed generation, public-production readiness, or SLA coverage.",
        )
        .arg(
            clap::Arg::new("pipeline")
                .long("pipeline")
                .short('p')
                .value_name("FILE")
                .help("Pipeline file to infer a bounded synthetic input schema from"),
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
                .help("Directory for Nickel import resolution when --pipeline is .ncl")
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
                .help("Write machine-readable generation summary to this JSON path"),
        )
}
