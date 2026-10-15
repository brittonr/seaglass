#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const USAGE: &str = "usage: check-steel-comparison-readiness <receipt.md>";
const SUCCESS: u8 = 0;
const FAILURE: u8 = 1;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(path) => {
            println!("steel comparison readiness receipt valid: {path}");
            std::process::ExitCode::from(SUCCESS)
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::from(FAILURE)
        }
    }
}

fn run() -> Result<String, String> {
    let path = std::env::args().nth(1).ok_or_else(|| USAGE.to_string())?;
    let content = std::fs::read_to_string(&path)
        .map_err(|source| format!("failed to read {path}: {source}"))?;
    seaglass_script_tools::steel_comparison_readiness::parse_and_validate_receipt(&content)
        .map_err(|source| source.to_string())?;
    Ok(path)
}
