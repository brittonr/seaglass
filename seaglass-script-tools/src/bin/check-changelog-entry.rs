#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

fn main() -> std::process::ExitCode {
    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("changelog entry check could not locate the repository: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let staged = match seaglass_script_tools::changelog_entry::staged_paths(&repo_root) {
        Ok(staged) => staged,
        Err(error) => {
            eprintln!("changelog entry check failed: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let missing = seaglass_script_tools::changelog_entry::missing_changelog_sources(&staged);
    if missing.is_empty() {
        println!("changelog entry check: PASS");
        return std::process::ExitCode::SUCCESS;
    }
    for path in &missing {
        eprintln!("{path}: staged crate source without a CHANGELOG.md entry");
    }
    eprintln!(
        "changelog entry check: FAIL (add an Unreleased entry to CHANGELOG.md, or SKIP=changelog-entry for a change with no user-visible effect)"
    );
    std::process::ExitCode::FAILURE
}
