//! CLI application construction.

mod args;
mod sharecmd;
mod subcommands;

/// Parse the command line for either binary.
///
/// `--help` and `--version` still print and exit 0, but a usage error exits with the
/// documented invalid-arguments code (3): clap's own code is 2, which the help reserves
/// for a missing file, so a script could not tell a typo from an absent input.
pub fn parse_or_exit(command: clap::Command) -> clap::ArgMatches {
    match command.try_get_matches() {
        Ok(matches) => matches,
        Err(error) => {
            let usage_error = error.use_stderr();
            let _ = error.print();
            if let Some(tip) = run_pipeline_tip(&error) {
                eprintln!("\n{tip}");
            }
            std::process::exit(if usage_error { 3 } else { 0 });
        }
    }
}

pub fn create_cli_app() -> clap::Command {
    clap::Command::new("Seaglass CLI")
        .version("0.1.0")
        .about("Command-line interface for Seaglass data transformation pipelines")
        .long_about(
            "Seaglass CLI - Data transformation pipeline executor\n\n\
             USAGE:\n    \
             seaglass-cli -p <PIPELINE> [OPTIONS]\n    \
             seaglass-cli validate -p <PIPELINE> [OPTIONS]\n    \
             seaglass-cli list-transformations\n    \
             seaglass-cli list-sql-functions [TEXT]\n    \
             seaglass-cli contracts [TRANSFORMATION]\n    \
             seaglass-cli schema-discovery --catalog <FILE> [OPTIONS]\n    \
             seaglass-cli new [OPTIONS]\n    \
             seaglass-cli convert <INPUT> <OUTPUT> [OPTIONS]\n    \
             seaglass-cli generate-data [OPTIONS]\n    \
             seaglass-cli process-ports --provider-port <FILE> [OPTIONS]\n    \
             seaglass-cli tui <INPUT> [OPTIONS]\n    \
             seaglass-cli diff <LEFT> <RIGHT> [OPTIONS]\n    \
             seaglass-cli connections [OPTIONS]\n    \
             seaglass-cli compile <PIPELINE.ncl> --out <DIR> | --verify <DIR>\n    \
             seaglass-cli share <mint|inspect|revoke> [OPTIONS]\n\n\
             SUBCOMMANDS:\n    \
             validate                 Validate pipeline configuration files\n    \
             list-transformations     List all available transformations (aliases: list, ls)\n    \
             list-sql-functions       List SQL functions for SqlQuery and rules (alias: sql-functions)\n    \
             contracts                Show parameter contracts for transformations\n    \
             schema-discovery         Query schema/type discovery catalogs\n    \
             new                      Generate a starter pipeline from a template\n    \
             convert                  Convert a pipeline between formats\n    \
             generate-data            Generate bounded deterministic synthetic data\n    \
             process-ports            Inspect attached process ports and run dry-run live preview\n    \
             tui                      Launch instant zero-dependency terminal table explorer\n    \
             diff                     Compare two tabular files for schema drift and row/cell mutations\n    \
             connections              List built-in lakehouse connectors and external process ports\n    \
             compile                  Compile or verify a deterministic BLAKE3-sealed pipeline bundle\n    \
             share                    Mint, inspect, and revoke 3-scope signed P2P share tickets\n\n\
             REQUIRED ARGUMENTS (for pipeline execution):\n    \
             -p, --pipeline <FILE>    Pipeline definition file (.ncl authored; .json/.sg/.pr/.prb compatibility)\n\n\
             EXIT CODES:\n    \
             0 - Success\n    \
             1 - General error (I/O, serialization, etc.)\n    \
             2 - Missing file error (pipeline or input file not found)\n    \
             3 - Invalid configuration/syntax error (validation, arguments)\n    \
             4 - Execution/runtime error (transformation failures, memory issues)",
        )
        .subcommand_required(false)
        .arg_required_else_help(false)
        // Run-level options do not apply to a subcommand; accepting them silently ignored
        // values such as `-i`, `--output`, and `--profile`.
        .args_conflicts_with_subcommands(true)
        .subcommand(subcommands::validate())
        .subcommand(subcommands::list())
        .subcommand(subcommands::sql_functions())
        .subcommand(subcommands::contracts())
        .subcommand(subcommands::schema())
        .subcommand(subcommands::new())
        .subcommand(subcommands::convert())
        .subcommand(subcommands::generate())
        .subcommand(subcommands::process_ports())
        .subcommand(subcommands::tui())
        .subcommand(subcommands::diff())
        .subcommand(subcommands::connections())
        .subcommand(subcommands::compile())
        .subcommand(sharecmd::share())
        .args(args::main())
        .args(args::io())
        .args(args::performance())
        .args(args::cache())
        .args(args::streaming())
        .args(args::parallel())
        .args(args::debug())
}

/// A pipeline is run with `-p <FILE>`, not a subcommand. When the unrecognized
/// subcommand is `run`/`exec`/`execute` or looks like a pipeline file, say so.
fn run_pipeline_tip(error: &clap::Error) -> Option<String> {
    debug_assert_ne!(error.to_string(), "");
    let clap::error::ContextValue::String(word) =
        error.get(clap::error::ContextKind::InvalidSubcommand)?
    else {
        return None;
    };
    debug_assert_ne!(word, "");
    let is_run_verb = matches!(
        word.to_ascii_lowercase().as_str(),
        "run" | "exec" | "execute"
    );
    let is_pipeline_file = [".ncl", ".json", ".sg", ".pr", ".prb"]
        .iter()
        .any(|suffix| word.ends_with(suffix));
    if !is_run_verb && !is_pipeline_file {
        return None;
    }
    let binary = std::env::args_os()
        .next()
        .and_then(|path| {
            std::path::Path::new(&path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "seaglass-cli".to_string());
    let file = if is_pipeline_file {
        word.as_str()
    } else {
        "<PIPELINE>"
    };
    Some(format!(
        "tip: run a pipeline by passing its file with -p: {binary} -p {file}"
    ))
}
