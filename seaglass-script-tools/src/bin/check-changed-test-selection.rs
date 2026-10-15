#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const HELP_FLAG: &str = "--help";
const USAGE: &str = "usage: check-changed-test-selection [PATH ...]\n\nWith PATH arguments, renders scoped verification guidance for those repository-relative paths. Without arguments, gathers changed paths from the current git or jj worktree.";
const SUCCESS_EXIT_CODE: i32 = 0;
const FAILURE_EXIT_CODE: i32 = 1;
const GIT_STATUS_PATH_START: usize = 3;

fn main() {
    let code = run().unwrap_or_else(|error| {
        eprintln!("{error}");
        FAILURE_EXIT_CODE
    });
    std::process::exit(code);
}

fn run() -> Result<i32, Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.iter().any(|arg| arg == HELP_FLAG) {
        println!("{USAGE}");
        return Ok(SUCCESS_EXIT_CODE);
    }

    let repo_root = resolve_repo_root()?;
    let raw_paths = if args.is_empty() {
        changed_paths_from_vcs(&repo_root)?
    } else {
        args
    };
    let normalized = normalize_paths(&raw_paths);
    let mut diagnostics = normalized.diagnostics;
    let report =
        seaglass_script_tools::changed_test_selection::select_changed_paths(&normalized.paths);
    diagnostics.extend(report.diagnostics);
    let final_report = seaglass_script_tools::changed_test_selection::SelectionReport {
        selections: report.selections,
        diagnostics,
    };
    println!(
        "{}",
        seaglass_script_tools::changed_test_selection::render_report(&final_report)
    );

    if final_report.is_success() {
        Ok(SUCCESS_EXIT_CODE)
    } else {
        Ok(FAILURE_EXIT_CODE)
    }
}

struct NormalizedPaths {
    paths: Vec<String>,
    diagnostics: Vec<seaglass_script_tools::changed_test_selection::Diagnostic>,
}

fn normalize_paths(paths: &[String]) -> NormalizedPaths {
    let mut normalized = Vec::new();
    let mut diagnostics = Vec::new();
    for path in paths {
        match seaglass_script_tools::changed_test_selection::normalize_path_arg(path) {
            Ok(value) => normalized.push(value),
            Err(error) => diagnostics.push(error),
        }
    }
    normalized.sort();
    normalized.dedup();
    NormalizedPaths {
        paths: normalized,
        diagnostics,
    }
}

fn resolve_repo_root() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    if let Ok(root) = std::env::var("ROOT") {
        Ok(std::path::PathBuf::from(root))
    } else {
        Ok(seaglass_script_tools::paths::current_repo_root()?)
    }
}

fn changed_paths_from_vcs(
    repo_root: &std::path::Path,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    if repo_root.join(".jj").is_dir() {
        return changed_paths_from_jj(repo_root);
    }
    changed_paths_from_git(repo_root)
}

fn changed_paths_from_git(
    repo_root: &std::path::Path,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let output = std::process::Command::new("git")
        .arg("status")
        .arg("--short")
        .current_dir(repo_root)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "git status --short failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }

    Ok(parse_git_status(&String::from_utf8_lossy(&output.stdout)))
}

fn changed_paths_from_jj(
    repo_root: &std::path::Path,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let output = std::process::Command::new("jj")
        .arg("diff")
        .arg("--summary")
        .current_dir(repo_root)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "jj diff --summary failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }

    Ok(parse_jj_summary(&String::from_utf8_lossy(&output.stdout)))
}

fn parse_git_status(text: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for line in text.lines() {
        if line.len() < GIT_STATUS_PATH_START {
            continue;
        }
        let raw_path = &line[GIT_STATUS_PATH_START..];
        paths.push(parse_rename_path(raw_path).to_string());
    }
    paths
}

fn parse_jj_summary(text: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = trimmed
            .split_once(' ')
            .map(|(_, rest)| rest.trim())
            .unwrap_or(trimmed);
        paths.push(parse_rename_path(path).to_string());
    }
    paths
}

fn parse_rename_path(raw: &str) -> &str {
    raw.rsplit_once(" -> ")
        .map(|(_, renamed)| renamed.trim())
        .unwrap_or_else(|| raw.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_git_status_paths_and_renames() {
        let paths = parse_git_status(
            " M seaglass-web/src/lib.rs\nR  old.rs -> scripts/new.sh\n?? docs/new.md\n",
        );

        assert_eq!(
            paths,
            vec![
                "seaglass-web/src/lib.rs".to_string(),
                "scripts/new.sh".to_string(),
                "docs/new.md".to_string(),
            ]
        );
    }

    #[test]
    fn parses_jj_summary_paths() {
        let paths = parse_jj_summary("M seaglass-pipeline/src/lib.rs\nA docs/new.md\n");

        assert_eq!(
            paths,
            vec![
                "seaglass-pipeline/src/lib.rs".to_string(),
                "docs/new.md".to_string(),
            ]
        );
    }
}
