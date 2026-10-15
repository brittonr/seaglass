type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

/// Functional core: parsed validate command options.
#[derive(Debug, Clone)]
pub struct Options {
    pub pipeline_path: String,
    pub verbose: bool,
    pub debug: bool,
}

/// Functional core: extract validate options from CLI arguments.
pub fn extract_options(matches: &clap::ArgMatches) -> Result<Options> {
    let pipeline_path = matches
        .get_one::<String>("pipeline")
        .cloned()
        .ok_or_else(|| Error::InvalidArguments {
            message: "Pipeline argument is required for validate command.\n\nUsage: cli validate -p <PIPELINE> [-v]\n\nExample: cli validate -p pipeline.ncl -v".to_string(),
        })?;

    Ok(Options {
        pipeline_path,
        verbose: matches.get_flag("verbose"),
        debug: matches.get_flag("debug"),
    })
}

/// Imperative shell: handles the validate subcommand.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches)?;
    debug_assert!(!options.pipeline_path.is_empty());

    if options.debug {
        seaglass_platform::diagnostics::announce_debug_enabled(0);
    }

    println!("Validating pipeline: {}", options.pipeline_path);

    file_exists(&options.pipeline_path)?;

    if options.pipeline_path.ends_with(".sg") {
        return handle_sg(&options);
    }

    // r[impl testing.architecture-dependency-enforcement-completion.scenario.selected-budgets]
    match seaglass_runtime::load_and_validate_pipeline(&options.pipeline_path) {
        Ok(pipeline) => {
            let violations = run_contract_validation(&pipeline);

            if violations.is_empty() {
                print_success();
            } else {
                println!("[OK] Pipeline structure valid");
                println!();
                for violation in &violations {
                    eprintln!("[WARN] {violation}");
                }
                eprintln!("\n{} parameter contract warning(s) found", violations.len());
            }

            if options.verbose {
                print_pipeline_details(&pipeline);
            }
            Ok(())
        }
        Err(error) => Err(convert_validation_error(Box::new(error))),
    }
}

/// Functional core: validate transformation parameters against registry metadata.
/// Returns a list of human-readable violation messages (empty = all good).
fn run_contract_validation(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    let metadata = seaglass_transformations::registry::list_transformations().unwrap_or_default();

    let pipeline_json = match serde_json::to_value(pipeline) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };

    seaglass_config_nickel::contract_validation::validate_pipeline_contracts(
        &pipeline_json,
        &metadata,
    )
    .into_iter()
    .map(|violation| violation.to_string())
    .collect()
}

/// Imperative shell: validate an Automerge .sg pipeline file.
fn handle_sg(options: &Options) -> Result<()> {
    debug_assert!(options.pipeline_path.ends_with(".sg"));

    let bytes = std::fs::read(&options.pipeline_path).map_err(|error| Error::PipelineConfig {
        reason: format!(
            "Failed to read .sg file '{}': {error}",
            options.pipeline_path
        ),
    })?;

    let pipeline = seaglass_pipeline_io::codecs::decode_project_pipeline(&bytes).map_err(
        |error| match error {
            seaglass_pipeline_io::codecs::ProjectPipelineDecodeError::Load(source) => {
                Error::PipelineConfig {
                    reason: format!(
                        "Failed to load Automerge document '{}': {source}",
                        options.pipeline_path
                    ),
                }
            }
            seaglass_pipeline_io::codecs::ProjectPipelineDecodeError::Materialize(source) => {
                Error::PipelineConfig {
                    reason: format!(
                        "Failed to materialize Automerge document '{}': {source}",
                        options.pipeline_path
                    ),
                }
            }
        },
    )?;

    let violations = run_contract_validation(&pipeline);

    if violations.is_empty() {
        print_success();
    } else {
        println!("[OK] Pipeline structure valid");
        println!();
        for violation in &violations {
            eprintln!("[WARN] {violation}");
        }
        eprintln!("\n{} parameter contract warning(s) found", violations.len());
    }

    if options.verbose {
        print_pipeline_details(&pipeline);
    }

    Ok(())
}

/// Functional core: checks if pipeline file exists, returns error data if not.
fn file_exists(pipeline_path: &str) -> Result<()> {
    let pipeline_path_buf = std::path::PathBuf::from(pipeline_path);
    if !pipeline_path_buf.exists() {
        return Err(Error::InputFileNotFound {
            path: pipeline_path_buf,
        });
    }
    Ok(())
}

/// Imperative shell: prints validation success to stdout.
fn print_success() {
    println!("[OK] Pipeline validation successful");
}

/// Imperative shell: prints pipeline details to stdout.
fn print_pipeline_details(pipeline: &seaglass_types::pipeline::Pipeline) {
    println!("\nPipeline details:");
    print_basic_info(pipeline);
    print_node_details(pipeline);
    print_io_configuration(pipeline);
}

/// Imperative shell: prints basic pipeline info to stdout.
fn print_basic_info(pipeline: &seaglass_types::pipeline::Pipeline) {
    println!("  Version: {}", pipeline.version);
    println!("  Nodes: {}", pipeline.pipeline.len());
}

/// Imperative shell: prints node details to stdout.
fn print_node_details(pipeline: &seaglass_types::pipeline::Pipeline) {
    for (index, node) in pipeline.pipeline.iter().enumerate() {
        print_single_node_details(index, node);
    }
}

/// Imperative shell: prints details for a single node to stdout.
fn print_single_node_details(index: usize, node: &seaglass_types::pipeline::Node) {
    println!("\n  Node {}: {}", index.saturating_add(1), node.name);
    println!("    ID: {}", node.id);
    println!("    Input source: {}", node.input_source);
    println!("    Transformations: {}", node.transformations.len());

    if !node.validations.is_empty() {
        print_node_validation_info(node);
    }
}

/// Imperative shell: prints node validation info to stdout.
fn print_node_validation_info(node: &seaglass_types::pipeline::Node) {
    println!(
        "    Validation rules: {} validations",
        node.validations.len()
    );
    let enabled_count = node
        .validations
        .iter()
        .filter(|validation| validation.enabled)
        .count();
    println!("    Enabled validations: {enabled_count}");
}

/// Imperative shell: prints I/O configuration to stdout.
fn print_io_configuration(pipeline: &seaglass_types::pipeline::Pipeline) {
    println!("\n  I/O Configuration:");
    println!("    Input files: {:?}", pipeline.io.input_files);
    println!("    Output file: {:?}", pipeline.io.output_file);
    println!("    Input format: {}", pipeline.io.input_format);
    println!("    Output format: {}", pipeline.io.output_format);
}

/// Functional core: converts validation errors to CLI error types.
fn convert_validation_error(error: Box<dyn std::error::Error + Send + Sync>) -> Error {
    if let Some(nickel_err) = error.downcast_ref::<seaglass_config_nickel::NickelError>() {
        Error::PipelineConfig {
            reason: format!("Config parsing error: {nickel_err}"),
        }
    } else {
        Error::PipelineValidation {
            details: error.to_string(),
        }
    }
}
