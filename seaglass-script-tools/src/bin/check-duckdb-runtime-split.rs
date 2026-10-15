#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_script_tools::connector_script_checks::*;

fn main() {
    if let Err(error) = check_duckdb_runtime_split() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
