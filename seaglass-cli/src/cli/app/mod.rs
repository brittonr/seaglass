//! CLI application construction.

mod args;
mod subcommands;

pub fn create_cli_app() -> clap::Command {
    clap::Command::new("Seaglass CLI")
        .version("0.1.0")
        .about("Command-line interface for Seaglass data transformation pipelines")
        .long_about(
            "Seaglass CLI - Data transformation pipeline executor\n\n\
             USAGE:\n    \
             seaglass-cli -p <PIPELINE> [OPTIONS]\n    \
             seaglass-cli validate -p <PIPELINE> [OPTIONS]\n    \
             seaglass-cli list-transformations\n\n\
             SUBCOMMANDS:\n    \
             validate                 Validate pipeline configuration files\n    \
             list-transformations     List all available transformations (aliases: list, ls)\n    \
             schema-discovery         Query schema/type discovery catalogs\n\n\
             REQUIRED ARGUMENTS (for pipeline execution):\n    \
             -p, --pipeline <FILE>    Pipeline definition file (.ncl authored, .json/.sg compatibility)\n\n\
             EXIT CODES:\n    \
             0 - Success\n    \
             1 - General error (I/O, serialization, etc.)\n    \
             2 - Missing file error (pipeline or input file not found)\n    \
             3 - Invalid configuration/syntax error (validation, arguments)\n    \
             4 - Execution/runtime error (transformation failures, memory issues)",
        )
        .subcommand_required(false)
        .arg_required_else_help(false)
        .subcommand(subcommands::validate())
        .subcommand(subcommands::list())
        .subcommand(subcommands::contracts())
        .subcommand(subcommands::schema())
        .subcommand(subcommands::new())
        .subcommand(subcommands::convert())
        .subcommand(subcommands::generate())
        .args(args::main())
        .args(args::io())
        .args(args::performance())
        .args(args::cache())
        .args(args::streaming())
        .args(args::parallel())
        .args(args::debug())
}
