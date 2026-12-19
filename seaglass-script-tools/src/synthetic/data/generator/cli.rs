pub(super) const BAD_FORMAT_MARKER: &str = "supports CSV output paths only";

const BAD_FORMAT_OUTPUT_NAME: &str = "bad.parquet";
const CLI_BINARY_NAME: &str = "seaglass-cli";
const CARGO_TARGET_DIR_ENV: &str = "CARGO_TARGET_DIR";
const DEBUG_PROFILE_DIR: &str = "debug";
const WORKSPACE_TARGET_DIR: &str = "target";
pub(super) const BAD_FORMAT_LOG_NAME: &str = "bad-format.log";
const BAD_FORMAT_ROW_TOTAL: u64 = 1;
const BAD_FORMAT_SEED: u64 = 1;
const OUTPUT_LIMIT_BYTES: u64 = 32_768;

pub(super) struct Request<'a> {
    pub repo_root: &'a std::path::Path,
    pub schema_path: &'a std::path::Path,
    pub rows: u64,
    pub seed: u64,
    pub mode: &'a str,
    pub out: std::path::PathBuf,
    pub summary_json: Option<std::path::PathBuf>,
}

struct CommandArgs<'a> {
    repo_root: &'a std::path::Path,
    schema_path: &'a std::path::Path,
    rows: u64,
    seed: u64,
    mode: &'a str,
    out: &'a std::path::Path,
}

pub(super) fn run(request: Request<'_>) -> super::Result<()> {
    debug_assert!(request.rows > 0);
    debug_assert!(!request.mode.is_empty());

    let mut command = base_command(CommandArgs {
        repo_root: request.repo_root,
        schema_path: request.schema_path,
        rows: request.rows,
        seed: request.seed,
        mode: request.mode,
        out: &request.out,
    });
    if let Some(summary_json) = request.summary_json {
        command = command
            .arg("--summary-json")
            .arg(summary_json.display().to_string());
    }
    command.run()?;
    Ok(())
}

pub(super) fn assert_bad_format_fails(
    repo_root: &std::path::Path,
    schema_path: &std::path::Path,
    out_dir: &std::path::Path,
) -> super::Result<()> {
    let output_path = out_dir.join(BAD_FORMAT_OUTPUT_NAME);
    let output = base_command(CommandArgs {
        repo_root,
        schema_path,
        rows: BAD_FORMAT_ROW_TOTAL,
        seed: BAD_FORMAT_SEED,
        mode: super::MODE_VALID,
        out: &output_path,
    })
    .run();

    handle_bad_format_output(out_dir, output)
}

/// Resolve the already-built CLI so probes validate its contract instead of
/// cargo's build diagnostics.
fn cli_binary(repo_root: &std::path::Path) -> std::path::PathBuf {
    debug_assert!(!repo_root.as_os_str().is_empty());

    let target_dir = std::env::var_os(CARGO_TARGET_DIR_ENV)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo_root.join(WORKSPACE_TARGET_DIR));
    target_dir.join(DEBUG_PROFILE_DIR).join(CLI_BINARY_NAME)
}

fn cli_command(repo_root: &std::path::Path) -> crate::command::Spec {
    let binary = cli_binary(repo_root);
    if binary.is_file() {
        return crate::command::Spec::new(binary.display().to_string());
    }
    crate::command::Spec::new("cargo")
        .arg("run")
        .arg("-q")
        .arg("-p")
        .arg("seaglass-cli")
        .arg("--bin")
        .arg(CLI_BINARY_NAME)
        .arg("--")
}

fn base_command(args: CommandArgs<'_>) -> crate::command::Spec {
    debug_assert!(args.rows > 0);
    debug_assert!(!args.mode.is_empty());

    cli_command(args.repo_root)
        .arg("generate-data")
        .arg("--schema")
        .arg(args.schema_path.display().to_string())
        .arg("--rows")
        .arg(args.rows.to_string())
        .arg("--seed")
        .arg(args.seed.to_string())
        .arg("--mode")
        .arg(args.mode)
        .arg("--out")
        .arg(args.out.display().to_string())
        .current_dir(args.repo_root)
        .env_default("RUSTC_WRAPPER", "")
        .env_default("RUSTC_BOOTSTRAP", "1")
        .output_limit_bytes(OUTPUT_LIMIT_BYTES)
}

fn handle_bad_format_output(
    out_dir: &std::path::Path,
    output: crate::command::Result<crate::command::Output>,
) -> super::Result<()> {
    match output {
        Ok(_) => Err(super::Error::ExpectedBadFormatFailure),
        Err(crate::command::Error::Failed { stdout, stderr, .. }) => {
            let log = format!("{stdout}{stderr}");
            super::files::write_file(&out_dir.join(BAD_FORMAT_LOG_NAME), &log)?;
            if log.contains(BAD_FORMAT_MARKER) {
                Ok(())
            } else {
                Err(super::Error::MissingBadFormatMarker)
            }
        }
        Err(error) => Err(error.into()),
    }
}
