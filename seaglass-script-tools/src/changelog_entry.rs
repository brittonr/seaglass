//! A staged change to crate source ships with a `CHANGELOG.md` entry.
//!
//! Every commit that touched `seaglass-*/src` in the history this check was written against
//! also touched the changelog; the pre-commit `changelog-entry` hook keeps it that way.
//! Use `SKIP=changelog-entry git commit ...` for a change that truly has no user-visible effect.

const CHANGELOG_PATH: &str = "CHANGELOG.md";
const CRATE_PREFIX: &str = "seaglass-";
const SOURCE_SEGMENT: &str = "/src/";
const RUST_EXTENSION: &str = ".rs";
const PATH_SEPARATOR: char = '\0';

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not run git diff --cached in {root}: {source}")]
    Spawn {
        root: String,
        source: std::io::Error,
    },
    #[error("git diff --cached failed in {root}: {stderr}")]
    Failed { root: String, stderr: String },
}

/// Staged crate-source paths that still need a changelog entry: empty when none are staged
/// or when `CHANGELOG.md` is staged too.
pub fn missing_changelog_sources(staged_paths: &[String]) -> Vec<String> {
    if staged_paths.iter().any(|path| path == CHANGELOG_PATH) {
        return Vec::new();
    }
    staged_paths
        .iter()
        .filter(|path| is_crate_source(path))
        .cloned()
        .collect()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "str::starts_with, contains and ends_with are not const on the pinned compiler"
    )
)]
fn is_crate_source(path: &str) -> bool {
    path.starts_with(CRATE_PREFIX)
        && path.contains(SOURCE_SEGMENT)
        && path.ends_with(RUST_EXTENSION)
}

/// Repo-relative paths in the git index that differ from `HEAD`, including deletions.
pub fn staged_paths(repo_root: &std::path::Path) -> Result<Vec<String>, Error> {
    assert!(!repo_root.as_os_str().is_empty());
    let output = std::process::Command::new("git")
        .args(["diff", "--cached", "--name-only", "-z"])
        .current_dir(repo_root)
        .output()
        .map_err(|source| Error::Spawn {
            root: repo_root.display().to_string(),
            source,
        })?;
    if !output.status.success() {
        return Err(Error::Failed {
            root: repo_root.display().to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .split(PATH_SEPARATOR)
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_string()).collect()
    }

    #[test]
    fn crate_source_without_changelog_is_reported() {
        let staged = paths(&["seaglass-sql/src/adapters/eval/calls.rs", "docs/regex.md"]);
        assert_eq!(
            missing_changelog_sources(&staged),
            paths(&["seaglass-sql/src/adapters/eval/calls.rs"])
        );
    }

    #[test]
    fn a_staged_changelog_satisfies_the_check() {
        let staged = paths(&["seaglass-sql/src/lib.rs", "CHANGELOG.md"]);
        assert!(missing_changelog_sources(&staged).is_empty());
    }

    #[test]
    fn tests_docs_and_manifests_need_no_entry() {
        let staged = paths(&[
            "seaglass-sql/tests/validationadapter/partb.rs",
            "seaglass-sql/Cargo.toml",
            "docs/sql-capability-inventory.md",
            "patches/polars-core/src/lib.rs",
        ]);
        assert!(missing_changelog_sources(&staged).is_empty());
    }
}
