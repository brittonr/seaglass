#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use seaglass_script_tools::octet::policy::{
    configured_facts, crate_or_file_allowance, evaluate, BroadAllowance,
};

const SUCCESS_EXIT_CODE: i32 = 0;
const FAILURE_EXIT_CODE: i32 = 1;
const ROOT_ENV: &str = "ROOT";
const MANIFEST_PATH: &str = "Cargo.toml";
const DYLINT_CONFIG_PATH: &str = "dylint.toml";
const RUST_EXTENSION: &str = "rs";
const MAX_DIRECTORY_DEPTH: usize = 32;
const SKIPPED_DIRECTORIES: &[&str] = &[
    ".git", ".jj", ".pi", "target", "vendor", "patches", "cairn", ".cairn", "evidence",
];

fn main() {
    match run() {
        Ok(()) => std::process::exit(SUCCESS_EXIT_CODE),
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(FAILURE_EXIT_CODE);
        }
    }
}

fn run() -> Result<(), String> {
    let root = repo_root()?;
    let manifest = read_required(&root.join(MANIFEST_PATH))?;
    let dylint_config = read_required(&root.join(DYLINT_CONFIG_PATH))?;
    let allowances = collect_broad_allowances(&root)?;
    let outcome = evaluate(&configured_facts(&manifest, &dylint_config, allowances)?);

    if outcome.valid {
        println!("octet deny-all policy ok");
        return Ok(());
    }

    for finding in &outcome.findings {
        eprintln!(
            "{} [{}]: {}",
            finding.code.as_str(),
            finding.setting,
            finding.message
        );
        eprintln!("  fix: {}", finding.action);
    }
    Err(format!(
        "octet deny-all policy rejected {} weakening mechanism(s)",
        outcome.findings.len()
    ))
}

fn repo_root() -> Result<std::path::PathBuf, String> {
    if let Some(root) = std::env::var_os(ROOT_ENV) {
        return Ok(std::path::PathBuf::from(root));
    }
    seaglass_script_tools::paths::current_repo_root().map_err(|error| error.to_string())
}

fn read_required(path: &std::path::Path) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map_err(|error| format!("failed to read {}: {error}", path.display()))
}

fn collect_broad_allowances(root: &std::path::Path) -> Result<Vec<BroadAllowance>, String> {
    let mut allowances = Vec::new();
    let mut frontier = vec![root.to_path_buf()];

    for _depth in 0..MAX_DIRECTORY_DEPTH {
        if frontier.is_empty() {
            return Ok(allowances);
        }
        let mut next_frontier = Vec::new();
        for directory in frontier {
            collect_directory(root, &directory, &mut next_frontier, &mut allowances)?;
        }
        frontier = next_frontier;
    }

    Err(format!(
        "source scan exceeded the explicit {MAX_DIRECTORY_DEPTH}-level directory bound"
    ))
}

fn collect_directory(
    root: &std::path::Path,
    directory: &std::path::Path,
    next_frontier: &mut Vec<std::path::PathBuf>,
    allowances: &mut Vec<BroadAllowance>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("failed to read {}: {error}", directory.display()))?;
    for entry_result in entries {
        let entry = entry_result
            .map_err(|error| format!("failed to inspect {}: {error}", directory.display()))?;
        let file_type = entry
            .file_type()
            .map_err(|error| format!("failed to inspect {}: {error}", entry.path().display()))?;
        let path = entry.path();
        if file_type.is_dir() {
            if !directory_is_skipped(&path) {
                next_frontier.push(path);
            }
            continue;
        }
        if file_type.is_file()
            && path.extension().and_then(std::ffi::OsStr::to_str) == Some(RUST_EXTENSION)
        {
            collect_file_allowance(root, &path, allowances)?;
        }
    }
    Ok(())
}

fn directory_is_skipped(path: &std::path::Path) -> bool {
    let Some(name) = path.file_name().and_then(std::ffi::OsStr::to_str) else {
        return false;
    };
    SKIPPED_DIRECTORIES.contains(&name)
}

fn collect_file_allowance(
    root: &std::path::Path,
    path: &std::path::Path,
    allowances: &mut Vec<BroadAllowance>,
) -> Result<(), String> {
    let source = read_required(path)?;
    let relative = path.strip_prefix(root).map_err(|error| {
        format!(
            "failed to make {} relative to {}: {error}",
            path.display(),
            root.display()
        )
    })?;
    let relative_text = relative.to_string_lossy();
    if let Some(allowance) = crate_or_file_allowance(&relative_text, &source) {
        allowances.push(allowance);
    }
    Ok(())
}
