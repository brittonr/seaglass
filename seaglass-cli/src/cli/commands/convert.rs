//! Convert pipelines between supported durable formats.
//!
//! Uses `PipelineFormat` from seaglass-pipeline-io as the single source of
//! truth for format support. Supports stdin (`-`) and stdout (`-`) for
//! Unix pipeline composability.
//!
//! When reading from stdin or writing to stdout, the `--from` / `--to`
//! flags specify the format (since there is no file extension to detect).

use crate::cli::shell::destinations::{admit_requested_files, RequestedFile};
use seaglass_pipeline_io::pipeline_format::{
    NickelPipelineCodec, PipelineDeserializeLimits, PipelineFormatError, PipelineNickelCodec,
};
use seaglass_types::pipeline::Pipeline;
use std::io::{self, Read};

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;
type Format = seaglass_pipeline_io::pipeline_format::PipelineFormat;

/// Sentinel value for stdin/stdout.
const STDIO_PATH: &str = "-";
const INPUT_FILE_LABEL: &str = "the input file";
const OUTPUT_FILE_LABEL: &str = "the output file";
const INPUT_OVERFLOW_PROBE_BYTES: usize = 1;

/// Parsed convert options.
#[derive(Debug, Clone)]
struct Options {
    input_path: String,
    output_path: String,
    input_format: Format,
    output_format: Format,
    import_paths: Vec<std::path::PathBuf>,
    overwrite: bool,
    json: bool,
}

/// Imperative shell: handle the convert subcommand.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches)?;
    debug_assert_ne!(options.input_path, "");
    debug_assert_ne!(options.output_path, "");

    let bytes = read_input(&options)?;
    let pipeline = deserialize_input(&options, &bytes).map_err(|error| Error::PipelineConfig {
        // `convert` accepts `--lib-path`; an unresolved Nickel import should say so, like
        // `validate` and a run do.
        reason: crate::cli::pipeline::execution::import_hint(format!(
            "Failed to parse {} input: {error}",
            options.input_format.display_name()
        )),
    })?;
    // A JSON input may carry keys the loader ignores (a misspelled `pipeline`, a `state_machine`
    // block); conversion drops them, so report them instead of losing them silently.
    let ignored_keys_warning = if options.input_path == STDIO_PATH {
        if options.input_format == Format::Json {
            std::str::from_utf8(&bytes).ok().and_then(|text| {
                crate::cli::pipeline::logging::ignored_json_keys_warning_for_text(
                    std::path::Path::new("<stdin>"),
                    text,
                )
            })
        } else {
            None
        }
    } else {
        crate::cli::pipeline::logging::ignored_json_keys_warning(std::path::Path::new(
            &options.input_path,
        ))
    };
    if let Some(warning) = ignored_keys_warning {
        eprintln!(
            "Warning: {}",
            crate::cli::results::console::escape_control_chars(&warning)
        );
    }
    let output_bytes =
        seaglass_pipeline_io::pipeline_format::serialize_pipeline(&pipeline, options.output_format)
            .map_err(|error| Error::PipelineConfig {
                reason: format!(
                    "Failed to serialize to {}: {error}",
                    options.output_format.display_name()
                ),
            })?;
    debug_assert_ne!(output_bytes.len(), 0);
    verify_serialized_pipeline(&options, &output_bytes)?;

    write_output(&options, &output_bytes)?;
    print_summary(&options, pipeline.pipeline.len())
}

/// Functional core: the produced bytes must load in their own format.
///
/// A JSON pipeline may carry parameters the strict Nickel contract rejects — the legacy
/// `Sort` `by`/`descending` form, for example — so serializing to Nickel used to publish a
/// file that `validate` then refused. Verify before publishing instead.
fn verify_serialized_pipeline(options: &Options, bytes: &[u8]) -> Result<()> {
    use seaglass_pipeline_io::pipeline_format::{
        deserialize_pipeline, deserialize_pipeline_with_limits_and_codecs, PipelineCodecSet,
    };
    debug_assert_ne!(bytes.len(), 0);
    debug_assert_ne!(options.output_path, "");

    let codec = NickelInputCodec {
        source_path: None,
        import_paths: &options.import_paths,
    };
    let reloaded = if options.output_format == Format::Nickel {
        deserialize_pipeline_with_limits_and_codecs(
            bytes,
            options.output_format,
            PipelineDeserializeLimits::default(),
            PipelineCodecSet::with_nickel_codec(&codec),
        )
    } else {
        deserialize_pipeline(bytes, options.output_format)
    };
    let pipeline = reloaded.map_err(|error| Error::PipelineConfig {
        reason: format!(
            "converted {} pipeline does not load: {error}; the source pipeline uses fields this format cannot carry",
            options.output_format.display_name()
        ),
    })?;
    // The Nickel loader enforces registry parameters but not the executor-managed ones
    // (`Export.csv_delimiter`, a split without a predicate), so a converted `.ncl` could
    // still be a file `validate` refuses. Other targets keep legacy shapes on purpose.
    if options.output_format == Format::Nickel {
        let violations =
            crate::cli::commands::validate::contract_violations(&pipeline).map_err(|error| {
                Error::PipelineConfig {
                    reason: format!("converted Nickel pipeline was not verified: {error}"),
                }
            })?;
        if !violations.is_empty() {
            return Err(Error::PipelineConfig {
                reason: format!(
                    "converted Nickel pipeline violates its parameter contracts: {}; fix the source pipeline first",
                    violations.join("; ")
                ),
            });
        }
    }
    Ok(())
}

/// Extract and validate options from CLI arguments.
fn extract_options(matches: &clap::ArgMatches) -> Result<Options> {
    debug_assert!(matches.ids().count() <= 16);
    let input_path =
        matches
            .get_one::<String>("input")
            .cloned()
            .ok_or_else(|| Error::InvalidArguments {
                message: "Input file is required.\n\nUsage: seaglass-cli convert <INPUT> <OUTPUT>"
                    .to_string(),
            })?;

    let output_path = matches
        .get_one::<String>("output")
        .cloned()
        .ok_or_else(|| Error::InvalidArguments {
            message: "Output file is required.\n\nUsage: seaglass-cli convert <INPUT> <OUTPUT>"
                .to_string(),
        })?;
    // `convert '' x.json` and `convert p.json ''` used to trip debug assertions (exit 101).
    if input_path.is_empty() {
        return Err(Error::InvalidArguments {
            message:
                "Input file path must not be empty.\n\nUsage: seaglass-cli convert <INPUT> <OUTPUT>"
                    .to_string(),
        });
    }
    if output_path.is_empty() {
        return Err(Error::InvalidArguments {
            message: "Output file path must not be empty.\n\nUsage: seaglass-cli convert <INPUT> <OUTPUT>"
                .to_string(),
        });
    }
    debug_assert_ne!(input_path, "");

    let from_flag = matches.get_one::<String>("from");
    let to_flag = matches.get_one::<String>("to");

    let input_format = resolve_format(&input_path, from_flag.map(String::as_str), "input")?;
    let output_format = resolve_format(&output_path, to_flag.map(String::as_str), "output")?;

    if output_path != STDIO_PATH {
        let output = std::path::Path::new(&output_path);
        if output.is_dir() {
            return Err(Error::InvalidArguments {
                message: format!("Output file '{output_path}' must name a file, not a directory"),
            });
        }
        if let Some(parent) = output.parent() {
            if !parent.as_os_str().is_empty() && parent.exists() && !parent.is_dir() {
                return Err(Error::InvalidArguments {
                    message: format!("Output parent is not a directory: '{output_path}'"),
                });
            }
        }
    }
    if input_path != STDIO_PATH {
        validate_input_file(&input_path)?;
        if output_path != STDIO_PATH {
            // Converting a file onto itself would replace authored source with a
            // regenerated export.
            admit_requested_files(&[
                RequestedFile::protected_source(
                    INPUT_FILE_LABEL,
                    std::path::Path::new(&input_path),
                ),
                RequestedFile::artifact(OUTPUT_FILE_LABEL, std::path::Path::new(&output_path)),
            ])?;
        }
    }

    Ok(Options {
        input_path,
        output_path,
        input_format,
        output_format,
        import_paths: crate::cli::shell::args::lib_paths_from_matches(matches)?,
        overwrite: matches.get_flag("overwrite"),
        json: matches.get_flag("json"),
    })
}

/// Resolve format from an explicit `--from`/`--to` flag, falling back to
/// file extension detection. Stdio (`-`) requires an explicit flag.
fn resolve_format(path: &str, flag: Option<&str>, role: &str) -> Result<Format> {
    debug_assert_ne!(role, "");

    if let Some(name) = flag {
        let format = Format::from_name(name).ok_or_else(|| Error::InvalidArguments {
            message: format!(
                "Unknown {role} format '{name}'. Supported: {}",
                format_names_help()
            ),
        })?;
        // The loader picks the format from the extension, so a flag that
        // contradicts it would publish an artifact this tool cannot read back.
        let mismatched_ext = (path != STDIO_PATH)
            .then(|| Format::from_extension(path))
            .flatten()
            .filter(|by_extension| *by_extension != format);
        if let Some(by_extension) = mismatched_ext {
            return Err(Error::InvalidArguments {
                message: format!(
                    "--{} '{name}' contradicts the extension of '{path}' ({}). Drop --{} or choose a path with a matching extension.",
                    role_to_flag(role),
                    by_extension.display_name(),
                    role_to_flag(role)
                ),
            });
        }
        return Ok(format);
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

fn validate_input_file(path: &str) -> Result<()> {
    debug_assert_ne!(path, "");
    let path = std::path::Path::new(path);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && parent.exists() && !parent.is_dir() {
            return Err(Error::InvalidArguments {
                message: format!(
                    "Input parent is not a directory: '{path}'",
                    path = path.display()
                ),
            });
        }
    }
    if !path.exists() {
        return Err(Error::InputFileNotFound {
            path: path.to_path_buf(),
        });
    }
    // A named pipe is a valid streaming source, but a directory is not a file at all.
    if path.is_dir() {
        return Err(Error::InvalidArguments {
            message: format!(
                "Input file '{}' is a directory, not a regular file",
                path.display()
            ),
        });
    }
    debug_assert!(!path.is_dir());
    Ok(())
}

fn deserialize_input(
    options: &Options,
    bytes: &[u8],
) -> std::result::Result<Pipeline, PipelineFormatError> {
    use seaglass_pipeline_io::pipeline_format::{
        deserialize_pipeline, deserialize_pipeline_with_limits_and_codecs, PipelineCodecSet,
    };

    if options.input_format != Format::Nickel {
        return deserialize_pipeline(bytes, options.input_format);
    }

    // Retain shared payload/depth/token admission for both input sources, while
    // preserving the source location for file-relative imports.
    let codec = NickelInputCodec {
        source_path: (options.input_path != STDIO_PATH)
            .then(|| std::path::Path::new(&options.input_path)),
        import_paths: &options.import_paths,
    };
    deserialize_pipeline_with_limits_and_codecs(
        bytes,
        options.input_format,
        PipelineDeserializeLimits::default(),
        PipelineCodecSet::with_nickel_codec(&codec),
    )
}

struct NickelInputCodec<'a> {
    source_path: Option<&'a std::path::Path>,
    import_paths: &'a [std::path::PathBuf],
}

impl PipelineNickelCodec for NickelInputCodec<'_> {
    fn encode(&self, pipeline: &Pipeline) -> std::result::Result<String, PipelineFormatError> {
        NickelPipelineCodec.encode(pipeline)
    }

    fn encode_styled(
        &self,
        pipeline: &Pipeline,
    ) -> std::result::Result<String, PipelineFormatError> {
        NickelPipelineCodec.encode_styled(pipeline)
    }

    fn decode(&self, text: &str) -> std::result::Result<Pipeline, PipelineFormatError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut pipeline: Pipeline = match self.source_path {
            Some(path) => seaglass_config_nickel::evaluate_pipeline_strict_source_at_path(
                text,
                path,
                self.import_paths,
            ),
            None => seaglass_config_nickel::evaluate_pipeline_strict_str_with_paths(
                text,
                self.import_paths,
            ),
        }
        .map_err(|error| {
            PipelineFormatError::DataLoading(format!(
                "Failed to deserialize pipeline from Nickel: {error}"
            ))
        })?;
        pipeline.force_rebuild_index();
        Ok(pipeline)
    }
}

/// Read file or stdin bytes within the shared pipeline payload budget.
fn read_input(options: &Options) -> Result<Vec<u8>> {
    let max_bytes = PipelineDeserializeLimits::default().max_payload_bytes;
    if options.input_path == STDIO_PATH {
        let stdin = io::stdin();
        read_bounded_input(stdin.lock(), max_bytes, Vec::new()).map_err(|error| {
            Error::PipelineConfig {
                reason: format!("Failed to read stdin: {error}"),
            }
        })
    } else {
        read_bounded_file(std::path::Path::new(&options.input_path), max_bytes).map_err(|error| {
            Error::PipelineConfig {
                reason: format!("Failed to read '{}': {error}", options.input_path),
            }
        })
    }
}

fn read_bounded_file(path: &std::path::Path, max_bytes: usize) -> io::Result<Vec<u8>> {
    let file = std::fs::File::open(path)?;
    let length = file.metadata()?.len();
    if length > u64::try_from(max_bytes).map_err(io::Error::other)? {
        return Err(input_limit_error(max_bytes));
    }
    let initial_capacity = usize::try_from(length).map_err(io::Error::other)?;
    read_bounded_input(file, max_bytes, Vec::with_capacity(initial_capacity))
}

fn read_bounded_input(
    mut reader: impl Read,
    max_bytes: usize,
    mut bytes: Vec<u8>,
) -> io::Result<Vec<u8>> {
    debug_assert!(max_bytes > 0);
    debug_assert_eq!(bytes.len(), 0);
    let read_limit = u64::try_from(max_bytes).map_err(io::Error::other)?;
    reader.by_ref().take(read_limit).read_to_end(&mut bytes)?;
    if bytes.len() == max_bytes {
        // Keep the overflow probe on the stack rather than growing the full buffer.
        let mut probe = [0; INPUT_OVERFLOW_PROBE_BYTES];
        match reader.read_exact(&mut probe) {
            Ok(()) => return Err(input_limit_error(max_bytes)),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {}
            Err(error) => return Err(error),
        }
    }
    Ok(bytes)
}

fn input_limit_error(max_bytes: usize) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Pipeline input exceeds byte limit {max_bytes}"),
    )
}

/// Write output bytes to a file or stdout.
fn write_output(options: &Options, bytes: &[u8]) -> Result<()> {
    if options.output_path == STDIO_PATH {
        crate::cli::shell::write_stdout(bytes)
    } else {
        // Atomic publication keeps an existing pipeline intact when the write or
        // rename fails, matching the other CLI artifact writers; without
        // `--overwrite` the destination must not exist, which the atomic
        // create-only class enforces without a check-then-write race.
        let class = if options.overwrite {
            seaglass_platform::output_publication::OutputPublicationClass::UserExport
        } else {
            seaglass_platform::output_publication::OutputPublicationClass::NewUserExport
        };
        crate::cli::shell::publication::publish(
            std::path::Path::new(&options.output_path),
            bytes,
            class,
        )
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                return Error::OutputExists {
                    path: std::path::PathBuf::from(&options.output_path),
                };
            }
            Error::output_write(options.output_path.as_str(), error)
        })
    }
}

fn conversion_json(options: &Options, node_count: usize) -> Result<String> {
    Ok(serde_json::to_string_pretty(&serde_json::json!({
        "input": format_input_label(&options.input_path, options.input_format),
        "output": format_output_label(&options.output_path, options.output_format),
        "input_format": options.input_format.display_name(),
        "output_format": options.output_format.display_name(),
        "nodes": node_count,
    }))?)
}

fn print_summary(options: &Options, node_count: usize) -> Result<()> {
    debug_assert_ne!(options.input_path, "");
    debug_assert_ne!(options.output_path, "");
    if options.json {
        let message = conversion_json(options, node_count)?;
        if options.output_path == STDIO_PATH {
            eprintln!("{message}");
        } else {
            println!("{message}");
        }
        return Ok(());
    }
    let message = format!(
        "[OK] Converted {} → {} ({} nodes)\n",
        format_input_label(&options.input_path, options.input_format),
        format_output_label(&options.output_path, options.output_format),
        node_count
    );
    if options.output_path == STDIO_PATH {
        eprint!("{message}");
        Ok(())
    } else {
        crate::cli::shell::write_stdout(message.as_bytes())
    }
}

/// Format the input side of the conversion summary ("pipeline.ncl" or "stdin (JSON)").
fn format_input_label(path: &str, format: Format) -> String {
    if path == STDIO_PATH {
        format!("stdin ({})", format.display_name())
    } else {
        crate::cli::results::console::escape_control_chars(path).into_owned()
    }
}

/// Format the output side of the conversion summary ("out.ncl" or "stdout (Nickel)").
fn format_output_label(path: &str, format: Format) -> String {
    if path == STDIO_PATH {
        format!("stdout ({})", format.display_name())
    } else {
        crate::cli::results::console::escape_control_chars(path).into_owned()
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
    const TEST_INPUT_MAX_BYTES: usize = 8;

    #[test]
    fn bounded_input_accepts_the_exact_limit() {
        let bytes = super::read_bounded_input(&b"12345678"[..], TEST_INPUT_MAX_BYTES, Vec::new())
            .expect("exactly the admitted byte count must be readable");
        assert_eq!(bytes, b"12345678");
    }

    #[test]
    fn bounded_input_stops_after_one_overflow_byte() {
        let mut input = std::io::Cursor::new(&b"123456789unread"[..]);
        let error = super::read_bounded_input(&mut input, TEST_INPUT_MAX_BYTES, Vec::new())
            .expect_err("oversized input must fail without consuming the rest");
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert_eq!(input.position(), 9);
    }

    #[test]
    fn bounded_file_input_accepts_the_limit_and_rejects_one_byte_over() {
        let directory = tempfile::tempdir().expect("create input budget fixtures");
        let admitted = directory.path().join("admitted.json");
        let rejected = directory.path().join("rejected.json");
        std::fs::write(&admitted, b"12345678").expect("write admitted input");
        std::fs::write(&rejected, b"123456789").expect("write oversized input");

        assert_eq!(
            super::read_bounded_file(&admitted, TEST_INPUT_MAX_BYTES)
                .expect("exactly the admitted file size must be readable"),
            b"12345678"
        );
        let error = super::read_bounded_file(&rejected, TEST_INPUT_MAX_BYTES)
            .expect_err("file size above the budget must fail");
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn json_summary_includes_formats_and_node_count() {
        let options = super::Options {
            input_path: "pipeline.ncl".to_string(),
            output_path: "pipeline.json".to_string(),
            input_format: super::Format::Nickel,
            output_format: super::Format::Json,
            import_paths: Vec::new(),
            overwrite: false,
            json: true,
        };
        let value = super::conversion_json(&options, 3).expect("serialize summary");
        let parsed: serde_json::Value = serde_json::from_str(&value).expect("valid JSON");
        assert_eq!(parsed["input_format"], "Nickel");
        assert_eq!(parsed["output_format"], "JSON");
        assert_eq!(parsed["nodes"], 3);
    }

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
    fn resolve_format_rejects_flag_extension_conflicts() {
        let error = super::resolve_format("out.ncl", Some("json"), "output")
            .expect_err("conflicting flag and extension must fail");

        match error {
            crate::cli::errors::Error::InvalidArguments { message } => {
                assert!(message.contains("contradicts"));
                assert!(message.contains("out.ncl"));
            }
            other => panic!("expected invalid arguments, got {other:?}"),
        }
    }

    #[test]
    fn resolve_format_allows_flags_for_unrecognized_extensions() {
        let format = super::resolve_format("out.txt", Some("json"), "output")
            .expect("unrecognized extensions defer to the flag");

        assert_eq!(
            format,
            seaglass_pipeline_io::pipeline_format::PipelineFormat::Json
        );
    }

    #[test]
    fn resolve_format_allows_matching_flag_and_extension() {
        let format = super::resolve_format("out.json", Some("json"), "output")
            .expect("matching flag and extension are fine");

        assert_eq!(
            format,
            seaglass_pipeline_io::pipeline_format::PipelineFormat::Json
        );
    }

    #[test]
    fn resolve_format_rejects_conflicting_flag_on_known_extension() {
        let err = super::resolve_format("pipeline.ncl", Some("json"), "input")
            .expect_err("a flag contradicting the extension must fail");
        let msg = format!("{err}");
        assert!(msg.contains("contradicts"), "unexpected message: {msg}");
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
    fn format_input_label_file() {
        let label = super::format_input_label("pipeline.ncl", super::Format::Nickel);
        assert_eq!(label, "pipeline.ncl");
    }

    #[test]
    fn format_input_and_output_labels_name_their_stdio_side() {
        assert_eq!(
            super::format_input_label("a\nb", super::Format::Json),
            "a\\nb"
        );
        assert_eq!(
            super::format_output_label("a\nb", super::Format::Nickel),
            "a\\nb"
        );
        assert_eq!(
            super::format_input_label("-", super::Format::Json),
            "stdin (JSON)"
        );
        assert_eq!(
            super::format_output_label("-", super::Format::Nickel),
            "stdout (Nickel)"
        );
    }
}
