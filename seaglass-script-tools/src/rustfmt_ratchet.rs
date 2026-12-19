//! A staged Rust file that was rustfmt-clean at `HEAD` stays rustfmt-clean.
//!
//! Much of the workspace predates formatting, so `cargo fmt --check` cannot gate commits;
//! this ratchet protects the files that are already clean. In the agent-text ablation
//! (`evidence/agent-text-ablation/results.md`) five of nine runs of one task left an
//! unformatted hunk in a file that had been clean. The pre-commit `rustfmt-ratchet` hook
//! runs it; `vendor/` and `patches/` keep upstream formatting and are not checked.

const RUSTFMT: &str = "rustfmt";
const GIT: &str = "git";
const RUST_EXTENSION: &str = ".rs";
const UPSTREAM_PREFIXES: [&str; 2] = ["vendor/", "patches/"];
const PATH_SEPARATOR: char = '\0';

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not run {program} in {root}: {source}")]
    Spawn {
        program: &'static str,
        root: String,
        source: std::io::Error,
    },
    #[error("{command} failed in {root}: {stderr}")]
    Failed {
        command: String,
        root: String,
        stderr: String,
    },
}

/// Rust paths the index modifies relative to `HEAD`. Added, renamed and deleted files are
/// out of scope: none has a `HEAD` version at the same path to compare with.
pub fn staged_modified_rust_paths(repo_root: &std::path::Path) -> Result<Vec<String>, Error> {
    assert!(!repo_root.as_os_str().is_empty());
    let stdout = run_git(
        repo_root,
        &["diff", "--cached", "--name-only", "--diff-filter=M", "-z"],
    )?;
    Ok(String::from_utf8_lossy(&stdout)
        .split(PATH_SEPARATOR)
        .filter(|path| {
            path.ends_with(RUST_EXTENSION)
                && !UPSTREAM_PREFIXES
                    .iter()
                    .any(|prefix| path.starts_with(prefix))
        })
        .map(str::to_string)
        .collect())
}

/// The paths whose `HEAD` version is rustfmt-clean and whose staged version is not.
pub fn regressed_paths(
    repo_root: &std::path::Path,
    paths: &[String],
) -> Result<Vec<String>, Error> {
    let mut regressed = Vec::with_capacity(paths.len());
    for path in paths {
        let head = run_git(repo_root, &["show", &format!("HEAD:{path}")])?;
        if is_formatted(repo_root, &head)? != Some(true) {
            continue;
        }
        let staged = run_git(repo_root, &["show", &format!(":{path}")])?;
        if is_formatted(repo_root, &staged)? == Some(false) {
            regressed.push(path.clone());
        }
    }
    Ok(regressed)
}

/// Whether rustfmt leaves `source` unchanged, or `None` when rustfmt cannot parse it.
/// rustfmt runs from `repo_root` so it reads the repository's `rustfmt.toml`, and reads
/// stdin so it does not visit the file's out-of-line child modules.
pub fn is_formatted(repo_root: &std::path::Path, source: &[u8]) -> Result<Option<bool>, Error> {
    use std::io::Write as _;
    let mut child = std::process::Command::new(RUSTFMT)
        .current_dir(repo_root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|source| spawn_error(repo_root, RUSTFMT, source))?;
    let Some(mut stdin) = child.stdin.take() else {
        return Err(spawn_error(
            repo_root,
            RUSTFMT,
            std::io::Error::other("stdin was not captured"),
        ));
    };
    let output = std::thread::scope(|scope| {
        let writer = scope.spawn(move || stdin.write_all(source));
        let output = child.wait_with_output();
        match writer.join() {
            Ok(Ok(())) => output,
            Ok(Err(error)) => Err(error),
            Err(_) => Err(std::io::Error::other("stdin writer panicked")),
        }
    })
    .map_err(|source| spawn_error(repo_root, RUSTFMT, source))?;
    Ok(output.status.success().then(|| output.stdout == source))
}

fn run_git(repo_root: &std::path::Path, args: &[&str]) -> Result<Vec<u8>, Error> {
    let output = std::process::Command::new(GIT)
        .args(args)
        .current_dir(repo_root)
        .output()
        .map_err(|source| spawn_error(repo_root, GIT, source))?;
    if !output.status.success() {
        return Err(Error::Failed {
            command: format!("{GIT} {}", args.join(" ")),
            root: repo_root.display().to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(output.stdout)
}

fn spawn_error(
    repo_root: &std::path::Path,
    program: &'static str,
    source: std::io::Error,
) -> Error {
    Error::Spawn {
        program,
        root: repo_root.display().to_string(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn verdict(source: &str) -> Option<bool> {
        is_formatted(&repo_root(), source.as_bytes()).expect("rustfmt runs")
    }

    #[test]
    fn formatting_changes_are_detected() {
        assert_eq!(verdict("fn main() {}\n"), Some(true));
        assert_eq!(verdict("fn  main( ){}\n"), Some(false));
    }

    #[test]
    fn the_repository_edition_applies() {
        // rustfmt's default edition, 2015, cannot parse an async block.
        assert_eq!(
            verdict("fn f() {\n    let _ = async move {};\n}\n"),
            Some(true)
        );
    }

    #[test]
    fn unparsable_source_gets_no_verdict() {
        assert_eq!(verdict("fn {\n"), None);
    }

    #[test]
    fn out_of_line_child_modules_are_not_visited() {
        assert_eq!(verdict("mod not_on_disk;\n"), Some(true));
    }
}
