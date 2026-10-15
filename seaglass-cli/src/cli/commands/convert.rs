//! Convert pipeline between formats: .ncl ↔ .sg ↔ .json
//!
//! Uses `PipelineFormat` from seaglass-pipeline as the single source of
//! truth for format support. Supports stdin (`-`) and stdout (`-`) for
//! Unix pipeline composability.
//!
//! When reading from stdin or writing to stdout, the `--from` / `--to`
//! flags specify the format (since there is no file extension to detect).

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;
type Format = seaglass_pipeline_io::pipeline_format::PipelineFormat;

/// Sentinel value for stdin/stdout.
const STDIO_PATH: &str = "-";

/// Parsed convert options.
#[derive(Debug, Clone)]
struct Options {
    input_path: String,
    output_path: String,
    input_format: Format,
    output_format: Format,
}

/// Imperative shell: handle the convert subcommand.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches)?;
    debug_assert!(!options.input_path.is_empty());
    debug_assert!(!options.output_path.is_empty());

    let bytes = read_input(&options)?;
    let pipeline =
        seaglass_pipeline_io::pipeline_format::deserialize_pipeline(&bytes, options.input_format)
            .map_err(|error| Error::PipelineConfig {
            reason: format!(
                "Failed to parse {} input: {error}",
                options.input_format.display_name()
            ),
        })?;
    let output_bytes =
        seaglass_pipeline_io::pipeline_format::serialize_pipeline(&pipeline, options.output_format)
            .map_err(|error| Error::PipelineConfig {
                reason: format!(
                    "Failed to serialize to {}: {error}",
                    options.output_format.display_name()
                ),
            })?;
    debug_assert!(!output_bytes.is_empty());

    write_output(&options, &output_bytes)?;
    print_summary(&options, pipeline.pipeline.len());
    Ok(())
}

/// Extract and validate options from CLI arguments.
fn extract_options(matches: &clap::ArgMatches) -> Result<Options> {
    let input_path =
        matches
            .get_one::<String>("input")
            .cloned()
            .ok_or_else(|| Error::InvalidArguments {
                message: "Input file is required.\n\nUsage: cli convert <INPUT> <OUTPUT>"
                    .to_string(),
            })?;

    let output_path = matches
        .get_one::<String>("output")
        .cloned()
        .ok_or_else(|| Error::InvalidArguments {
            message: "Output file is required.\n\nUsage: cli convert <INPUT> <OUTPUT>".to_string(),
        })?;
    debug_assert!(!input_path.is_empty());
    debug_assert!(!output_path.is_empty());

    let from_flag = matches.get_one::<String>("from");
    let to_flag = matches.get_one::<String>("to");

    let input_format = resolve_format(&input_path, from_flag.map(String::as_str), "input")?;
    let output_format = resolve_format(&output_path, to_flag.map(String::as_str), "output")?;

    if input_path != STDIO_PATH {
        validate_file_exists(&input_path)?;
    }

    Ok(Options {
        input_path,
        output_path,
        input_format,
        output_format,
    })
}

/// Resolve format from an explicit `--from`/`--to` flag, falling back to
/// file extension detection. Stdio (`-`) requires an explicit flag.
fn resolve_format(path: &str, flag: Option<&str>, role: &str) -> Result<Format> {
    debug_assert!(!role.is_empty());

    if let Some(name) = flag {
        return Format::from_name(name).ok_or_else(|| Error::InvalidArguments {
            message: format!(
                "Unknown {role} format '{name}'. Supported: {}",
                format_names_help()
            ),
        });
    }

    if path == STDIO_PATH {
        return Err(Error::InvalidArguments {
            message: format!(
                "--{} is required when using '-' for {role}. Supported: {}",
                role_to_flag(role),
                format_names_help()
            ),
        });
    }

    Format::from_extension(path).ok_or_else(|| Error::InvalidArguments {
        message: format!(
            "Cannot determine {role} format for '{}'. Supported extensions: {}",
            path,
            Format::all_extensions_csv()
        ),
    })
}

fn role_to_flag(role: &str) -> &str {
    match role {
        "input" => "from",
        "output" => "to",
        _ => role,
    }
}

fn validate_file_exists(path: &str) -> Result<()> {
    if !std::path::Path::new(path).exists() {
        return Err(Error::InputFileNotFound {
            path: std::path::PathBuf::from(path),
        });
    }
    Ok(())
}

/// Read input bytes from a file or stdin.
fn read_input(options: &Options) -> Result<Vec<u8>> {
    if options.input_path == STDIO_PATH {
        let mut buf = Vec::new();
        let mut stdin = std::io::stdin();
        std::io::Read::read_to_end(&mut stdin, &mut buf).map_err(|error| {
            Error::PipelineConfig {
                reason: format!("Failed to read stdin: {error}"),
            }
        })?;
        Ok(buf)
    } else {
        std::fs::read(&options.input_path).map_err(|error| Error::PipelineConfig {
            reason: format!("Failed to read '{}': {error}", options.input_path),
        })
    }
}

/// Write output bytes to a file or stdout.
fn write_output(options: &Options, bytes: &[u8]) -> Result<()> {
    if options.output_path == STDIO_PATH {
        let mut stdout = std::io::stdout();
        std::io::Write::write_all(&mut stdout, bytes).map_err(|error| Error::PipelineConfig {
            reason: format!("Failed to write to stdout: {error}"),
        })
    } else {
        std::fs::write(&options.output_path, bytes).map_err(|error| Error::PipelineConfig {
            reason: format!("Failed to write '{}': {error}", options.output_path),
        })
    }
}

fn print_summary(options: &Options, node_count: usize) {
    let message = format!(
        "[OK] Converted {} → {} ({} nodes)",
        format_source_label(&options.input_path, options.input_format),
        format_source_label(&options.output_path, options.output_format),
        node_count
    );
    if options.output_path == STDIO_PATH {
        eprintln!("{message}");
    } else {
        println!("{message}");
    }
}

/// Format a human-readable source label (e.g., "pipeline.ncl" or "stdin (Nickel)").
fn format_source_label(path: &str, format: Format) -> String {
    if path == STDIO_PATH {
        format!("stdin/stdout ({})", format.display_name())
    } else {
        path.to_string()
    }
}

/// Help text listing all format names.
fn format_names_help() -> String {
    seaglass_pipeline_io::pipeline_format::ALL_FORMATS
        .iter()
        .map(|format| format!("{} (.{})", format.extension(), format.extension()))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    const BAD_EXTENSION_ERROR: &str = "csv";
    const BAD_FLAG_ERROR: &str = "yaml";

    #[test]
    fn resolve_format_from_extension() {
        assert_eq!(
            super::resolve_format("pipeline.ncl", None, "input").unwrap(),
            super::Format::Nickel
        );
        assert_eq!(
            super::resolve_format("pipeline.json", None, "output").unwrap(),
            super::Format::Json
        );
        assert_eq!(
            super::resolve_format("pipeline.sg", None, "input").unwrap(),
            super::Format::SeaglassBinary
        );
    }

    #[test]
    fn resolve_format_explicit_flag_overrides_extension() {
        assert_eq!(
            super::resolve_format("pipeline.ncl", Some("json"), "input").unwrap(),
            super::Format::Json
        );
    }

    #[test]
    fn resolve_format_stdio_requires_flag() {
        let err = super::resolve_format("-", None, "input").unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("--from"), "error should mention --from: {msg}");
    }

    #[test]
    fn resolve_format_stdio_with_flag() {
        assert_eq!(
            super::resolve_format("-", Some("json"), "output").unwrap(),
            super::Format::Json
        );
    }

    #[test]
    fn resolve_format_unknown_extension_rejected() {
        let err = super::resolve_format("data.csv", None, "input").unwrap_err();
        let msg = format!("{err}");
        assert!(
            msg.contains(BAD_EXTENSION_ERROR),
            "error should mention the bad file: {msg}"
        );
    }

    #[test]
    fn resolve_format_unknown_flag_rejected() {
        let err = super::resolve_format("-", Some(BAD_FLAG_ERROR), "input").unwrap_err();
        let msg = format!("{err}");
        assert!(
            msg.contains(BAD_FLAG_ERROR),
            "error should mention the bad format: {msg}"
        );
    }

    #[test]
    fn format_source_label_file() {
        let label = super::format_source_label("pipeline.ncl", super::Format::Nickel);
        assert_eq!(label, "pipeline.ncl");
    }

    #[test]
    fn format_source_label_stdio() {
        let label = super::format_source_label("-", super::Format::Json);
        assert!(label.contains("stdin/stdout"));
        assert!(label.contains("JSON"));
    }
}
