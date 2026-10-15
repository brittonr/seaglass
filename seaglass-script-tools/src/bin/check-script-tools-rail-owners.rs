#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_script_tools::paths;
use seaglass_script_tools::rail::owner_partition::{self, SourceFile};

const GENERAL_FAILURE_EXIT_CODE: u8 = 1;
const SUCCESS_MESSAGE: &str = "script-tools rail owner guard passed";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(report) => {
            println!(
                "{SUCCESS_MESSAGE}: selected_family={} files_checked={} compatibility_aliases_checked={} canonical_callers_checked={}",
                report.selected_family,
                report.files_checked,
                report.compatibility_aliases_checked,
                report.canonical_callers_checked
            );
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::from(GENERAL_FAILURE_EXIT_CODE)
        }
    }
}

fn run() -> Result<owner_partition::Report, Box<dyn std::error::Error>> {
    let repo_root = paths::current_repo_root()?;
    let sources = read_required_sources(&repo_root)?;
    let report = owner_partition::validate_sources(&sources)?;
    Ok(report)
}

fn read_required_sources(
    repo_root: &std::path::Path,
) -> Result<Vec<SourceFile>, Box<dyn std::error::Error>> {
    debug_assert!(!repo_root.as_os_str().is_empty());

    let required_paths = owner_partition::required_paths();
    let mut sources = Vec::with_capacity(required_paths.len());
    for path in required_paths {
        let full_path = repo_root.join(path);
        let contents = std::fs::read_to_string(&full_path).map_err(|source| {
            std::io::Error::new(
                source.kind(),
                format!(
                    "could not read rail owner source {}: {source}",
                    full_path.display()
                ),
            )
        })?;
        sources.push(SourceFile::new(path, contents));
    }
    Ok(sources)
}
