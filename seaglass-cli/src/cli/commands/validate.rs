type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

/// Functional core: parsed validate command options.
#[derive(Debug, Clone)]
pub struct Options {
    pub pipeline_path: String,
    pub verbose: bool,
    pub debug: bool,
    pub json: bool,
}

/// Functional core: extract validate options from CLI arguments.
pub fn extract_options(matches: &clap::ArgMatches) -> Result<Options> {
    let pipeline_path = matches
        .get_one::<String>("pipeline")
        .cloned()
        .ok_or_else(|| Error::InvalidArguments {
            message: "Pipeline argument is required for validate command.\n\nUsage: seaglass-cli validate -p <PIPELINE> [-v]\n\nExample: seaglass-cli validate -p pipeline.ncl -v".to_string(),
        })?;

    Ok(Options {
        pipeline_path,
        verbose: matches.get_flag("verbose"),
        debug: matches.get_flag("debug"),
        json: matches.get_flag("json"),
    })
}

/// Imperative shell: handles the validate subcommand.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches)?;
    // `validate -p ''` used to trip a debug assertion (exit 101); an empty path is treated like
    // a missing file, as `-p ''` already is for a run.
    if options.pipeline_path.is_empty() {
        return Err(crate::cli::errors::Error::InputFileNotFound {
            path: std::path::PathBuf::from(&options.pipeline_path),
        });
    }
    debug_assert_ne!(options.pipeline_path, "");
    debug_assert!(matches.ids().count() <= 16);

    if options.debug {
        seaglass_platform::diagnostics::announce_debug_enabled(0);
    }

    if !options.json {
        println!("Validating pipeline: {}", options.pipeline_path);
    }

    file_exists(&options.pipeline_path)?;

    let import_paths = crate::cli::shell::args::lib_paths_from_matches(matches)?;
    // r[impl testing.architecture-dependency-enforcement-completion.scenario.selected-budgets]
    match seaglass_runtime::load_and_validate_pipeline_with_paths(
        &options.pipeline_path,
        &import_paths,
    ) {
        Ok(pipeline) => {
            if let Some(details) = crate::cli::pipeline::logging::export_over_pipeline_violation(
                &pipeline,
                std::path::Path::new(&options.pipeline_path),
            ) {
                return Err(Error::PipelineValidation { details });
            }
            let violations = contract_violations(&pipeline)
                .map_err(ContractCheckUnavailable::into_validation_error)?;

            report_contract_violations(&violations, options.json)?;
            // A declared role that contradicts the node's transformations fails the run at
            // preflight; report it here so validate does not say [OK] first.
            seaglass_runtime::executor_compat::validate_node_roles(&pipeline).map_err(|error| {
                Error::PipelineValidation {
                    details: error.to_string(),
                }
            })?;
            // The CLI and `seaglass-run` are file-driven: the run refuses a pipeline with
            // nowhere to read or publish, so `validate` must not report [OK] for one.
            if pipeline.io.input_files().is_empty()
                && pipeline.io.source_endpoint().is_none()
                && pipeline.io.source_endpoints().is_empty()
            {
                return Err(Error::PipelineValidation {
                    details:
                        "file-driven runtime requires an input file in the pipeline or request overrides"
                            .to_string(),
                });
            }
            if let Err(details) = seaglass_runtime::executor_compat::validate_input_file_paths(
                pipeline.io.input_files(),
            ) {
                return Err(Error::PipelineValidation { details });
            }
            let mut csv_warnings = Vec::new();
            let mut header_only_warnings = Vec::new();
            let mut all_header_only = pipeline.io.has_header
                && pipeline.io.input_format == seaglass_kernel::pipeline::ParsedFileFormat::Csv
                && !pipeline.io.input_files().is_empty();
            // The run opens every declared input; a permission failure was an execution
            // error (exit 4) after `validate` said [OK]. Opening a regular file is cheap and
            // names the path before any row work starts.
            for input in pipeline.io.input_files() {
                match std::fs::File::open(input) {
                    Ok(file) => {
                        validate_open_input_metadata(input, &file, pipeline.io.input_format)?;
                        match pipeline.io.input_format {
                            seaglass_kernel::pipeline::ParsedFileFormat::Csv => {
                                if let Err(details) =
                                    seaglass_runtime::executor_compat::validate_csv_input_file(
                                        std::path::Path::new(input),
                                    )
                                {
                                    return Err(Error::PipelineValidation { details });
                                }
                                if pipeline.io.has_header {
                                    let delimiter =
                                        seaglass_runtime::executor_compat::pipeline_csv_delimiter(
                                            &pipeline.io.delimiter,
                                        )
                                        .map_err(|details| Error::PipelineValidation { details })?;
                                    if let Err(details) =
                                        seaglass_runtime::executor_compat::validate_csv_input_header(
                                            std::path::Path::new(input),
                                            delimiter,
                                        )
                                    {
                                        return Err(Error::PipelineValidation { details });
                                    }
                                    csv_warnings.extend(
                                        seaglass_runtime::executor_compat::csv_header_name_warnings(
                                            std::path::Path::new(input),
                                            delimiter,
                                        ),
                                    );
                                }
                                if let Some(warning) =
                                    seaglass_runtime::executor_compat::blank_csv_record_warning(
                                        std::path::Path::new(input),
                                    )
                                {
                                    csv_warnings.push(warning);
                                }
                                if pipeline.io.has_header {
                                    if let Some(warning) =
                                        seaglass_runtime::executor_compat::csv_header_only_warning(
                                            std::path::Path::new(input),
                                        )
                                    {
                                        header_only_warnings.push(warning);
                                    } else {
                                        all_header_only = false;
                                    }
                                } else {
                                    all_header_only = false;
                                }
                            }
                            seaglass_kernel::pipeline::ParsedFileFormat::Parquet => {
                                if let Err(details) =
                                    seaglass_runtime::executor_compat::validate_parquet_input_file(
                                        std::path::Path::new(input),
                                    )
                                {
                                    return Err(Error::PipelineValidation { details });
                                }
                            }
                            seaglass_kernel::pipeline::ParsedFileFormat::Excel => {
                                if let Err(details) =
                                    seaglass_runtime::executor_compat::validate_excel_input_file(
                                        std::path::Path::new(input),
                                    )
                                {
                                    return Err(Error::PipelineValidation { details });
                                }
                            }
                            seaglass_kernel::pipeline::ParsedFileFormat::Json => {
                                if let Err(details) =
                                    seaglass_runtime::executor_compat::validate_json_input_file(
                                        std::path::Path::new(input),
                                    )
                                {
                                    return Err(Error::PipelineValidation { details });
                                }
                            }
                            seaglass_kernel::pipeline::ParsedFileFormat::Xml => {
                                if let Err(details) =
                                    seaglass_runtime::executor_compat::validate_xml_input_file(
                                        std::path::Path::new(input),
                                    )
                                {
                                    return Err(Error::PipelineValidation { details });
                                }
                            }
                            _ => {}
                        }
                    }
                    Err(source) => {
                        return Err(Error::PipelineValidation {
                            details: format!("Input file is not readable: '{input}': {source}"),
                        });
                    }
                }
            }
            // A step that reads a column the input lacks fails the run (exit 4);
            // report it here. Only steps the column analyzer models exactly are checked.
            let input_columns = single_input_columns(&pipeline)?;
            if let Some(details) = input_columns
                .as_deref()
                .and_then(|columns| missing_input_column_violation(&pipeline, columns))
            {
                // A header warning (a wrong delimiter, a repeated name) usually explains
                // the missing column; it would otherwise never print.
                let details = if csv_warnings.is_empty() {
                    details
                } else {
                    format!("{details}. {}", csv_warnings.join(". "))
                };
                return Err(Error::PipelineValidation { details });
            }
            // The runtime treats a blank path as no output file; a whitespace-only path
            // passed this check and `validate` said [OK] for a pipeline the run refused.
            let has_output_file = pipeline
                .io
                .output_file()
                .is_some_and(|path| !path.trim().is_empty());
            if !has_output_file
                && pipeline.io.sink_endpoint().is_none()
                && pipeline.io.sink_endpoints().is_empty()
            {
                return Err(Error::PipelineValidation {
                    details:
                        "file-driven runtime requires an output file in the pipeline or request overrides"
                            .to_string(),
                });
            }
            // The sink applies this policy when it writes, so an absolute or traversing
            // `io.output_file` failed the run as an execution error (exit 4) after `validate`
            // said OK. The checks are pure, so they belong here.
            if let Some(details) = output_path_violation(&pipeline) {
                return Err(Error::PipelineValidation { details });
            }
            if let Some(details) = output_parent_escapes_working_directory(&pipeline) {
                return Err(Error::PipelineValidation { details });
            }
            if let Some(details) = pipeline.io.output_file().and_then(output_leaf_is_directory) {
                return Err(Error::PipelineValidation { details });
            }
            let mut warnings = Vec::new();
            for warning in csv_warnings {
                eprintln!(
                    "[WARN] {}",
                    crate::cli::results::console::escape_control_chars(&warning)
                );
                warnings.push(warning);
            }
            if all_header_only {
                for warning in header_only_warnings {
                    eprintln!(
                        "[WARN] {}",
                        crate::cli::results::console::escape_control_chars(&warning)
                    );
                    warnings.push(warning);
                }
            }
            // A rule naming a missing column cannot run; in the default `warn` mode the
            // run still succeeds, so this is a warning, not a refusal.
            for warning in input_columns
                .as_deref()
                .map_or_else(Vec::new, |columns| {
                    missing_rule_column_warnings(&pipeline, columns)
                })
                .into_iter()
                .chain(sql_type_warnings(&pipeline))
            {
                eprintln!(
                    "[WARN] {}",
                    crate::cli::results::console::escape_control_chars(&warning)
                );
                warnings.push(warning);
            }
            for warning in crate::cli::pipeline::logging::pipeline_warnings(&pipeline) {
                eprintln!(
                    "[WARN] {}",
                    crate::cli::results::console::escape_control_chars(&warning)
                );
                warnings.push(warning);
            }
            if let Some(warning) = crate::cli::pipeline::logging::ignored_json_keys_warning(
                std::path::Path::new(&options.pipeline_path),
            ) {
                eprintln!(
                    "[WARN] {}",
                    crate::cli::results::console::escape_control_chars(&warning)
                );
                warnings.push(warning);
            }

            if options.json {
                let summary = serde_json::json!({
                    "pipeline": options.pipeline_path,
                    "valid": true,
                    "nodes": pipeline.pipeline.len(),
                    "transformations": pipeline.pipeline.iter().map(|node| node.transformations.len()).sum::<usize>(),
                    "warnings": warnings,
                });
                println!("{}", serde_json::to_string_pretty(&summary)?);
            } else {
                print_success();
                if options.verbose {
                    print_pipeline_details(&pipeline);
                }
            }
            Ok(())
        }
        Err(error) => Err(convert_validation_error(Box::new(error))),
    }
}

fn validate_open_input_metadata(
    input: &str,
    file: &std::fs::File,
    format: seaglass_kernel::pipeline::ParsedFileFormat,
) -> Result<()> {
    debug_assert_ne!(input, "");
    let Ok(metadata) = file.metadata() else {
        return Ok(());
    };
    let length = metadata.len();
    if length == 0 {
        return Err(Error::PipelineValidation {
            details: format!("Input file is empty: '{input}'"),
        });
    }
    const WHOLE_FILE_LIMIT: u64 =
        seaglass_runtime::executor_compat::DEFAULT_WHOLE_FILE_READ_LIMIT_BYTES;
    if matches!(
        format,
        seaglass_kernel::pipeline::ParsedFileFormat::Json
            | seaglass_kernel::pipeline::ParsedFileFormat::Xml
    ) && length > WHOLE_FILE_LIMIT
    {
        return Err(Error::PipelineValidation {
            details: format!(
                "Whole-file read limit exceeded for '{input}': {length} bytes > {WHOLE_FILE_LIMIT} bytes"
            ),
        });
    }
    debug_assert!(length > 0);
    Ok(())
}

/// The column names of the pipeline's single input, when it is a headed CSV
/// file without repeated names or a Parquet file; otherwise `None`.
pub(crate) fn single_input_columns(
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> Result<Option<Vec<String>>> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    let [input] = pipeline.io.input_files() else {
        return Ok(None);
    };
    debug_assert_ne!(input, "");
    let path = std::path::Path::new(input);
    match pipeline.io.input_format {
        seaglass_kernel::pipeline::ParsedFileFormat::Csv if pipeline.io.has_header => {
            let delimiter =
                seaglass_runtime::executor_compat::pipeline_csv_delimiter(&pipeline.io.delimiter)
                    .map_err(|details| Error::PipelineValidation { details })?;
            Ok(seaglass_runtime::executor_compat::csv_input_column_names(
                path, delimiter,
            ))
        }
        seaglass_kernel::pipeline::ParsedFileFormat::Parquet => {
            Ok(seaglass_runtime::executor_compat::parquet_input_column_names(path))
        }
        _ => Ok(None),
    }
}

/// One warning per SqlQuery step that reads the pipeline input first and fails on
/// the input's column types (sampled from the first CSV records, or a Parquet
/// footer). The run may widen a sampled type, so these warn rather than fail.
pub(crate) fn sql_type_warnings(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    let [input] = pipeline.io.input_files() else {
        return Vec::new();
    };
    debug_assert_ne!(input, "");
    let path = std::path::Path::new(input);
    let schema = match pipeline.io.input_format {
        seaglass_kernel::pipeline::ParsedFileFormat::Csv if pipeline.io.has_header => {
            let Ok(delimiter) =
                seaglass_runtime::executor_compat::pipeline_csv_delimiter(&pipeline.io.delimiter)
            else {
                return Vec::new();
            };
            seaglass_runtime::executor_compat::csv_sampled_input_schema(path, delimiter)
        }
        seaglass_kernel::pipeline::ParsedFileFormat::Parquet => {
            seaglass_runtime::executor_compat::parquet_input_schema(path)
        }
        _ => None,
    };
    let Some(schema) = schema else {
        return Vec::new();
    };
    // Planning never reads the clock's value for these checks; a fixed instant keeps this pure.
    let instant = chrono::DateTime::<chrono::Utc>::UNIX_EPOCH;
    seaglass_runtime::executor_compat::sql_type_warnings(pipeline, &schema, instant)
        .into_iter()
        .map(|warning| {
            format!(
                "node '{}' transformation {}: SQL query is likely to fail with the input's column types: {}",
                warning.node_id, warning.transformation, warning.reason
            )
        })
        .collect()
}

/// One warning per enabled validation rule column the input lacks: such a rule
/// cannot run, and the default `warn` mode lets the run succeed.
pub(crate) fn missing_rule_column_warnings(
    pipeline: &seaglass_types::pipeline::Pipeline,
    columns: &[String],
) -> Vec<String> {
    seaglass_runtime::executor_compat::missing_validation_columns(pipeline, columns)
        .into_iter()
        .map(|missing| {
            format!(
                "validation '{}' in node '{}' names column '{}', which the input does not have; the rule cannot run",
                missing.rule, missing.node_id, missing.column
            )
        })
        .collect()
}

/// A transformation in a node that reads the pipeline's input directly,
/// naming a column the input does not have.
pub(crate) fn missing_input_column_violation(
    pipeline: &seaglass_types::pipeline::Pipeline,
    columns: &[String],
) -> Option<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert!(columns.len() <= 100_000);
    // Column references never depend on the clock; a fixed instant keeps this pure.
    let instant = chrono::DateTime::<chrono::Utc>::UNIX_EPOCH;
    seaglass_runtime::executor_compat::first_missing_input_column(pipeline, columns, instant).map(|missing| {
        match &missing.problem {
            seaglass_runtime::executor_compat::InputStepProblem::MissingColumn(column) => format!(
                "node '{}' transformation {} reads column '{}', which is not among its columns at that step ({})",
                missing.node_id.escape_debug(),
                missing.transformation,
                column.escape_debug(),
                missing.available.join(", ").escape_debug()
            ),
            seaglass_runtime::executor_compat::InputStepProblem::InvalidSql(reason) => format!(
                "node '{}' transformation {}: SQL query will fail: {}",
                missing.node_id.escape_debug(),
                missing.transformation,
                crate::cli::results::console::escape_control_chars(reason)
            ),
        }
    })
}

/// Functional core: the reason the pipeline's `io.output_file` fails the output path policy.
///
/// Returns `None` when the pipeline publishes through a provider sink or names a relative,
/// contained file. A path that names an existing directory needs the filesystem and stays an
/// execution-time error.
pub(crate) fn output_path_violation(
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> Option<String> {
    let output_file = pipeline.io.output_file()?;
    seaglass_runtime::executor_compat::validate_relative_output_path(output_file)
        .err()
        .map(|error| error.to_string())
}

/// Imperative shell: the sink refuses an output parent whose symlink resolves outside the cwd.
///
/// The lexical policy cannot see this, so the run failed after `validate` said `[OK]`. A
/// missing parent is left to execution: `validate` must not require destinations to exist.
fn output_parent_escapes_working_directory(
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> Option<String> {
    pipeline.io.output_file().and_then(output_parent_violation)
}

/// Imperative shell: parent-directory policy for one authored output path.
pub(crate) fn output_parent_violation(output_file: &str) -> Option<String> {
    debug_assert!(output_file.len() <= 65_536);
    let output_path = std::path::Path::new(output_file);
    let canonical_root = std::env::current_dir().ok()?.canonicalize().ok()?;
    debug_assert!(canonical_root.is_absolute());
    let canonical_parent = match output_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        Some(parent) => canonical_root.join(parent).canonicalize().ok()?,
        None => canonical_root.clone(),
    };
    if !canonical_parent.starts_with(&canonical_root) {
        return Some(
            "Output path rejected by policy: output path escapes the allowed output root"
                .to_string(),
        );
    }
    // The run failed with `Failed to write output ...: not a directory` after `validate`
    // said OK. A missing parent stays execution-time; an existing non-directory cannot be
    // created by any run.
    if !canonical_parent.is_dir() {
        return Some(format!("Output parent is not a directory: '{output_file}'"));
    }
    None
}

/// Imperative shell: the sink refuses an output leaf that resolves to a directory.
///
/// `output path is a directory` was an execution error after `validate` said `[OK]`. A
/// symlink to a directory counts, as it does for the sink; the sink replaces a leaf file
/// symlink, but refuses one whose target is a directory.
pub(crate) fn output_leaf_is_directory(output_file: &str) -> Option<String> {
    std::path::Path::new(output_file)
        .is_dir()
        .then(|| "Output path rejected by policy: output path is a directory".to_string())
}

/// Imperative shell: print contract violations and fail the validation.
///
/// A missing required parameter or a misspelled parameter fails at execution,
/// so `validate` must not exit successfully when one is found.
fn report_contract_violations(violations: &[String], json: bool) -> Result<()> {
    if violations.is_empty() {
        return Ok(());
    }
    debug_assert_ne!(violations.len(), 0);
    debug_assert!(violations.len() <= 100_000);

    if !json {
        println!("[OK] Pipeline structure valid");
        println!();
    }
    for violation in violations {
        eprintln!(
            "[ERROR] {}",
            crate::cli::results::console::escape_control_chars(violation)
        );
    }
    eprintln!(
        "\n{} parameter contract violation(s) found",
        violations.len()
    );
    Err(Error::PipelineValidation {
        details: format!("{} parameter contract violation(s) found", violations.len()),
    })
}

/// The contract check could not run, so it vouches for nothing: callers must refuse or
/// warn, never read it as "no violations".
#[derive(Debug, thiserror::Error)]
pub(crate) enum ContractCheckUnavailable {
    #[error("cannot list transformation metadata for contract validation: {0}")]
    Metadata(String),
    #[error("cannot serialize the pipeline for contract validation: {0}")]
    Serialization(#[from] serde_json::Error),
}

impl ContractCheckUnavailable {
    /// A command that refuses contract violations refuses an unchecked pipeline too.
    pub(crate) fn into_validation_error(self) -> Error {
        Error::PipelineValidation {
            details: self.to_string(),
        }
    }
}

/// Functional core: validate transformation parameters against registry metadata.
/// Returns human-readable violation messages (empty = all good). `validate`,
/// `--validate-contracts`, the run-time warning, and `convert`'s Nickel check all use
/// this one check, and each must handle `Err` (fail closed).
pub(crate) fn contract_violations(
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> std::result::Result<Vec<String>, ContractCheckUnavailable> {
    let metadata = seaglass_transformations::registry::list_transformations()
        .map_err(|error| ContractCheckUnavailable::Metadata(error.to_string()))?;
    let pipeline_json = serde_json::to_value(pipeline)?;

    let mut violations: Vec<String> =
        seaglass_config_nickel::contract_validation::validate_pipeline_contracts(
            &pipeline_json,
            &metadata,
        )
        .into_iter()
        .map(|violation| violation.to_string())
        .collect();
    // Registry metadata omits executor-managed transforms; check their
    // required parameters here so `validate` catches them too.
    violations.extend(
        crate::cli::commands::executor_managed::contract_violations(&pipeline_json)
            .into_iter()
            .map(|violation| violation.to_string()),
    );
    Ok(violations)
}

/// Cap on contract violations named in one run-time warning before the rest are counted.
const MAX_WARNED_CONTRACT_VIOLATIONS: usize = 5;

/// Pure: the warning a run prints for contract violations it does not refuse, or for a
/// contract check that could not run. Authored Nickel pipelines are checked when they
/// load; JSON and `.sg` pipelines are not, so a misspelled optional parameter (`colums`
/// for Deduplicate's `columns`) was dropped and the transformation ran with its default.
pub(crate) fn unchecked_contracts_warning(
    checked: &std::result::Result<Vec<String>, ContractCheckUnavailable>,
) -> Option<String> {
    debug_assert!(MAX_WARNED_CONTRACT_VIOLATIONS > 0);
    let violations = match checked {
        Ok(violations) => violations,
        Err(unavailable) => {
            return Some(format!(
                "transformation parameter contracts were not checked: {unavailable}"
            ));
        }
    };
    if violations.is_empty() {
        return None;
    }
    debug_assert_ne!(violations.len(), 0);
    let shown = violations
        .iter()
        .take(MAX_WARNED_CONTRACT_VIOLATIONS)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("; ");
    let more = match violations
        .len()
        .saturating_sub(MAX_WARNED_CONTRACT_VIOLATIONS)
    {
        0 => String::new(),
        rest => format!("; and {rest} more"),
    };
    Some(format!(
        "transformation parameters break their contracts, and this run does not check them: \
         {shown}{more}. A parameter the transformation does not know is ignored; \
         `seaglass-cli validate` and `seaglass-cli --validate-contracts` refuse such a pipeline"
    ))
}

/// Functional core: checks if pipeline file exists, returns error data if not.
fn file_exists(pipeline_path: &str) -> Result<()> {
    let pipeline_path_buf = std::path::PathBuf::from(pipeline_path);
    if !pipeline_path_buf.exists() {
        return Err(Error::InputFileNotFound {
            path: pipeline_path_buf,
        });
    }
    // A directory named like a pipeline is a load failure, not a missing
    // extension; match the execution path's pre-check.
    if !pipeline_path_buf.is_file() {
        let source = std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "pipeline file does not exist or is not a regular file",
        );
        return Err(Error::pipeline_load(pipeline_path_buf, source));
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
    // Node names, ids, and referenced input ids are pipeline-authored; a raw newline would
    // break the detail block into extra lines.
    let escape = crate::cli::results::console::escape_control_chars;
    println!(
        "\n  Node {}: {}",
        index.saturating_add(1),
        escape(&node.name)
    );
    println!("    ID: {}", escape(&node.id));
    println!(
        "    Input source: {}",
        escape(&node.input_source.to_string())
    );
    println!("    Transformations: {}", node.transformations.len());

    if !node.validations.is_empty() {
        print_node_validation_info(node);
    }
}

/// Imperative shell: prints node validation info to stdout.
fn print_node_validation_info(node: &seaglass_types::pipeline::Node) {
    // The count reads like the `Transformations: 1` line above; "1 validations" did not.
    println!("    Validation rules: {}", node.validations.len());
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
    println!("    Input: {:?}", pipeline.io.input);
    println!("    Output: {:?}", pipeline.io.output);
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
        let message = error.to_string();
        if let Some(path) = Error::missing_input_path(&message) {
            return Error::InputFileNotFound {
                path: std::path::PathBuf::from(path),
            };
        }
        Error::PipelineValidation {
            details: crate::cli::pipeline::execution::import_hint(
                Error::without_validation_prefix(&message).to_string(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unavailable() -> ContractCheckUnavailable {
        match serde_json::from_str::<u8>("not json") {
            Ok(_) => panic!("the fixture must fail to parse"),
            Err(error) => ContractCheckUnavailable::Serialization(error),
        }
    }

    #[test]
    fn an_unavailable_contract_check_warns_instead_of_passing() {
        let warning = unchecked_contracts_warning(&Err(unavailable()));

        assert!(
            warning
                .as_deref()
                .is_some_and(|text| text
                    .contains("contracts were not checked: cannot serialize the pipeline")),
            "{warning:?}"
        );
        assert_eq!(unchecked_contracts_warning(&Ok(Vec::new())), None);
    }

    #[test]
    fn an_unavailable_contract_check_refuses_validation() {
        let error = unavailable().into_validation_error();

        assert!(
            matches!(&error, Error::PipelineValidation { details }
                if details.starts_with("cannot serialize the pipeline for contract validation")),
            "{error:?}"
        );
    }
}
