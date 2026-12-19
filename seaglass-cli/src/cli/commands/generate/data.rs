use crate::cli::shell::destinations::{admit_requested_files, RequestedFile};
use seaglass_platform_core::download::payload::{CsvFormulaPolicy, Exported};
use seaglass_sample_data_provider::synthetic_data;

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

const DEFAULT_ROWS: usize = 10;
const DEFAULT_SEED: u64 = 0;
const CSV_EXTENSION: &str = "csv";
const CSV_FORMAT_LABEL: &str = "csv";
const UNKNOWN_INPUT_LABEL: &str = "<unknown>";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Options {
    pipeline_path: Option<std::path::PathBuf>,
    schema_path: Option<std::path::PathBuf>,
    import_paths: Vec<std::path::PathBuf>,
    rows: usize,
    seed: u64,
    mode: synthetic_data::SyntheticGenerationMode,
    out_path: std::path::PathBuf,
    summary_path: Option<std::path::PathBuf>,
    overwrite: bool,
}

impl Options {
    fn input_identity(&self) -> String {
        self.schema_path
            .as_ref()
            .or(self.pipeline_path.as_ref())
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| UNKNOWN_INPUT_LABEL.to_string())
    }
}

#[derive(Debug, serde::Serialize)]
struct Summary {
    dataset: String,
    input: String,
    seed: u64,
    rows: usize,
    mode: synthetic_data::SyntheticGenerationMode,
    output_format: String,
    csv_formula_policy: CsvFormulaPolicy,
    columns: Vec<String>,
    warnings: Vec<synthetic_data::SyntheticGenerationWarning>,
    output: String,
}

pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches)?;
    debug_assert_ne!(options.out_path.as_os_str(), "");
    validate_output_paths(&options)?;
    // Refuse both destinations before publishing either: writing `--out` and then failing on an
    // existing `--summary-json` left a new CSV beside the error.
    ensure_destinations_absent(&options)?;
    let (result, bytes) = generate(&options)?;
    debug_assert_ne!(bytes.content.len(), 0);
    write_output(&options.out_path, &bytes.content, options.overwrite)?;

    let generation_summary = result.summary;
    let summary = Summary {
        dataset: generation_summary.dataset,
        input: options.input_identity(),
        seed: generation_summary.seed,
        rows: generation_summary.rows,
        mode: generation_summary.mode,
        output_format: CSV_FORMAT_LABEL.to_string(),
        csv_formula_policy: bytes
            .csv_formula_policy
            .expect("CSV export declares its formula policy"),
        columns: generation_summary.columns,
        warnings: generation_summary.warnings,
        output: options.out_path.display().to_string(),
    };
    write_summary(&options, &summary)?;
    if options.summary_path.is_some() {
        // With --summary-json the summary (and its warnings) goes only to the file; surface the
        // warnings on stderr so a run that fell back to a default column does not look clean.
        for warning in &summary.warnings {
            eprintln!(
                "Warning: {}",
                crate::cli::results::console::escape_control_chars(&warning.message)
            );
        }
    }
    // Stdout carries the machine-readable summary when --summary-json is
    // absent, so the human confirmation belongs on stderr.
    eprintln!(
        "[OK] Generated {} synthetic rows at {}",
        summary.rows,
        crate::cli::results::console::escape_control_chars(&options.out_path.display().to_string())
    );
    Ok(())
}

fn extract_options(matches: &clap::ArgMatches) -> Result<Options> {
    let pipeline_path = matches
        .get_one::<String>("pipeline")
        .map(std::path::PathBuf::from);
    let schema_path = matches
        .get_one::<String>("schema")
        .map(std::path::PathBuf::from);
    if pipeline_path.is_some() == schema_path.is_some() {
        return Err(Error::InvalidArguments {
            message: "provide exactly one of --pipeline or --schema".to_string(),
        });
    }
    let has_pipeline_path = pipeline_path.is_some();
    let has_schema_path = schema_path.is_some();
    assert_ne!(has_pipeline_path, has_schema_path);
    assert_eq!(
        usize::from(has_pipeline_path).saturating_add(usize::from(has_schema_path)),
        1
    );
    let out_path = matches
        .get_one::<String>("out")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| Error::InvalidArguments {
            message: "missing required --out path".to_string(),
        })?;
    Ok(Options {
        pipeline_path,
        schema_path,
        // Reuse the shared resolution so --lib-path is validated and
        // SEAGLASS_LIB_PATH applies here exactly as it does to pipeline runs.
        import_paths: crate::cli::shell::args::lib_paths_from_matches(matches)?,
        rows: parse_rows(matches)?,
        seed: parse_u64(matches, "seed", DEFAULT_SEED)?,
        mode: matches
            .get_one::<String>("mode")
            .map(String::as_str)
            .unwrap_or("valid")
            .parse()
            .map_err(
                |error: synthetic_data::SyntheticDataError| Error::InvalidArguments {
                    message: error.to_string(),
                },
            )?,
        out_path,
        summary_path: matches
            .get_one::<String>("summary-json")
            .map(std::path::PathBuf::from),
        overwrite: matches.get_flag("overwrite"),
    })
}

fn generate(
    options: &Options,
) -> Result<(synthetic_data::SyntheticGenerationResult, Exported<Vec<u8>>)> {
    debug_assert_ne!(
        options.schema_path.is_some(),
        options.pipeline_path.is_some()
    );
    debug_assert!(options.rows <= MAX_GENERATE_ROWS);
    if let Some(schema_path) = &options.schema_path {
        let bytes =
            std::fs::read(schema_path).map_err(|error| Error::read_failure(schema_path, error))?;
        let spec = serde_json::from_slice::<synthetic_data::SyntheticDatasetSpec>(
            crate::cli::commands::strip_utf8_bom(&bytes),
        )
        .map_err(|error| Error::InvalidArguments {
            message: format!("invalid --schema file '{}': {error}", schema_path.display()),
        })?;
        let result = synthetic_data::generate_synthetic_dataset(
            synthetic_data::SyntheticGenerationRequest {
                spec: spec.clone(),
                seed: options.seed,
                rows: options.rows,
                mode: options.mode,
            },
        )
        .map_err(|error| Error::InvalidArguments {
            message: error.to_string(),
        })?;
        // The in-memory writer only fails on schema/data problems (escaped header collisions,
        // formula-policy conflicts), so report them as invalid configuration rather than an
        // output-write failure that names a file nothing has tried to write yet.
        let csv =
            synthetic_data::synthetic_dataset_to_csv(&spec, &result.rows).map_err(|error| {
                Error::InvalidArguments {
                    message: error.to_string(),
                }
            })?;
        return Ok((result, csv));
    }

    let pipeline_path = options
        .pipeline_path
        .as_ref()
        .ok_or_else(|| Error::InvalidArguments {
            message: "provide --pipeline when --schema is absent".to_string(),
        })?;
    // A missing --pipeline file is a missing file (exit 2), as for a run and as --schema
    // already reports; a load failure in an existing file stays a configuration error.
    if !pipeline_path.is_file() {
        return Err(crate::cli::errors::Error::pipeline_load(
            pipeline_path.clone(),
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "pipeline file does not exist or is not a regular file",
            ),
        ));
    }
    let pipeline =
        seaglass_pipeline_io::service::load_pipeline_file(pipeline_path, &options.import_paths)
            .map_err(|error| Error::PipelineConfig {
                // An unresolved Nickel import is a missing `--lib-path`, as for a run.
                reason: crate::cli::pipeline::execution::import_hint(error.to_string()),
            })?;
    let fixture = synthetic_data::generate_synthetic_dataset_from_pipeline_adapter(
        &pipeline,
        options.seed,
        options.rows,
        options.mode,
    )
    .map_err(|error| Error::InvalidArguments {
        message: error.to_string(),
    })?;
    Ok((fixture.generation, fixture.csv))
}

/// Maximum rows one `generate-data` invocation materializes.
///
/// The generator builds every row in memory before it writes the CSV, and the tool exists
/// for local fixtures. The bound matches the default execution sink row limit, so a
/// mistyped `--rows 100000000` fails instead of filling the heap and the disk.
const MAX_GENERATE_ROWS: usize = 1_000_000;

fn parse_rows(matches: &clap::ArgMatches) -> Result<usize> {
    let rows = parse_usize(matches, "rows", DEFAULT_ROWS)?;
    if rows > MAX_GENERATE_ROWS {
        return Err(Error::InvalidArguments {
            message: format!(
                "--rows {rows} exceeds the maximum {MAX_GENERATE_ROWS} generated rows; generate a smaller fixture"
            ),
        });
    }
    Ok(rows)
}

fn parse_usize(matches: &clap::ArgMatches, name: &str, default_value: usize) -> Result<usize> {
    matches
        .get_one::<String>(name)
        .map(|value| {
            value
                .parse::<usize>()
                .map_err(|error| Error::InvalidArguments {
                    message: format!("invalid --{name} value '{value}': {error}"),
                })
        })
        .unwrap_or(Ok(default_value))
}

fn parse_u64(matches: &clap::ArgMatches, name: &str, default_value: u64) -> Result<u64> {
    matches
        .get_one::<String>(name)
        .map(|value| {
            value
                .parse::<u64>()
                .map_err(|error| Error::InvalidArguments {
                    message: format!("invalid --{name} value '{value}': {error}"),
                })
        })
        .unwrap_or(Ok(default_value))
}

fn validate_output_paths(options: &Options) -> Result<()> {
    debug_assert_ne!(options.out_path.as_os_str(), "");
    crate::cli::shell::destinations::reject_stdio_path("--out", &options.out_path)?;
    if let Some(summary_path) = &options.summary_path {
        crate::cli::shell::destinations::reject_stdio_path("--summary-json", summary_path)?;
    }
    ensure_csv_output_extension(&options.out_path)?;
    ensure_destination_shapes(options)?;
    ensure_input_parent_shapes(options)?;
    let mut files = vec![RequestedFile::artifact("--out", &options.out_path)];
    if let Some(summary_path) = &options.summary_path {
        files.push(RequestedFile::artifact("--summary-json", summary_path));
    }
    if let Some(schema_path) = &options.schema_path {
        files.push(RequestedFile::protected_source(
            "the --schema file",
            schema_path,
        ));
    }
    if let Some(pipeline_path) = &options.pipeline_path {
        files.push(RequestedFile::protected_source(
            "the --pipeline file",
            pipeline_path,
        ));
    }
    debug_assert_ne!(files.len(), 0);
    admit_requested_files(&files)
}

/// Imperative shell: refuse an existing destination before either artifact is written.
fn ensure_destination_shapes(options: &Options) -> Result<()> {
    debug_assert_ne!(options.out_path.as_os_str(), "");
    for path in std::iter::once(&options.out_path).chain(options.summary_path.as_ref()) {
        if path.is_dir() {
            return Err(Error::InvalidArguments {
                message: format!(
                    "Output file '{}' must name a file, not a directory",
                    path.display()
                ),
            });
        }
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && parent.exists() && !parent.is_dir() {
                return Err(Error::InvalidArguments {
                    message: format!("Output parent is not a directory: '{}'", path.display()),
                });
            }
        }
    }
    debug_assert!(!options.out_path.is_dir());
    Ok(())
}

/// Imperative shell: refuse an existing destination before either artifact is written.
fn ensure_input_parent_shapes(options: &Options) -> Result<()> {
    for (label, path) in [
        ("--schema", options.schema_path.as_ref()),
        ("--pipeline", options.pipeline_path.as_ref()),
    ] {
        let Some(path) = path else {
            continue;
        };
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && parent.exists() && !parent.is_dir() {
                return Err(Error::InvalidArguments {
                    message: format!("{label} parent is not a directory: '{}'", path.display()),
                });
            }
        }
    }
    Ok(())
}

fn ensure_destinations_absent(options: &Options) -> Result<()> {
    if options.overwrite {
        return Ok(());
    }
    for path in std::iter::once(&options.out_path).chain(options.summary_path.as_ref()) {
        // A dangling symlink has no target, so `exists()` reports false; the entry itself is
        // what an overwrite would replace (matching the platform's publication check).
        if std::fs::symlink_metadata(path).is_ok() {
            return Err(Error::OutputExists {
                path: path.to_path_buf(),
            });
        }
    }
    Ok(())
}

/// Publication class for a generated artifact: replacing an existing file needs `--overwrite`.
fn publication_class(
    overwrite: bool,
) -> seaglass_platform::output_publication::OutputPublicationClass {
    use seaglass_platform::output_publication::OutputPublicationClass;

    if overwrite {
        OutputPublicationClass::UserExport
    } else {
        OutputPublicationClass::NewUserExport
    }
}

/// Map a publication failure: an existing destination without `--overwrite` is a user error.
fn publication_error(path: &std::path::Path, error: std::io::Error) -> Error {
    if error.kind() == std::io::ErrorKind::AlreadyExists {
        return Error::OutputExists {
            path: path.to_path_buf(),
        };
    }
    Error::OutputWrite {
        path: path.to_path_buf(),
        source: Box::new(error),
    }
}

fn ensure_csv_output_extension(path: &std::path::Path) -> Result<()> {
    if !path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(CSV_EXTENSION))
    {
        return Err(Error::InvalidArguments {
            message: "generate-data currently supports CSV output paths only".to_string(),
        });
    }
    Ok(())
}

fn write_output(path: &std::path::Path, bytes: &[u8], overwrite: bool) -> Result<()> {
    ensure_csv_output_extension(path)?;
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    crate::cli::shell::publication::publish(path, bytes, publication_class(overwrite))
        .map_err(|error| publication_error(path, error))
}

fn write_summary(options: &Options, summary: &Summary) -> Result<()> {
    let mut json = serde_json::to_vec_pretty(summary)?;
    if let Some(path) = &options.summary_path {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)?;
        }
        crate::cli::shell::publication::publish(path, &json, publication_class(options.overwrite))
            .map_err(|error| publication_error(path, error))?;
    } else {
        json.push(b'\n');
        crate::cli::shell::write_stdout(&json)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
