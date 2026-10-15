#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use seaglass_script_tools::octet::precommit::rails::{
    evaluate, ExpectedRails, GuardRequest, InstalledHook,
};

const SUCCESS_EXIT_CODE: i32 = 0;
const FAILURE_EXIT_CODE: i32 = 1;
const ROOT_ENV: &str = "ROOT";
const SELF_TEST_ARG: &str = "--self-test";
const PRE_COMMIT_CONFIG_PATH: &str = ".pre-commit-config.yaml";
const DYLINT_CONFIG_PATH: &str = "dylint.toml";
const GIT_ADMIN_PATH: &str = ".git";
const INSTALLED_HOOK_SUFFIX: &str = "hooks/pre-commit";
const GITDIR_PREFIX: &str = "gitdir:";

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
    if std::env::args().any(|arg| arg == SELF_TEST_ARG) {
        println!("octet pre-commit rails self-test ok");
        return Ok(());
    }

    let root = repo_root()?;
    let pre_commit_config = read_required(&root, PRE_COMMIT_CONFIG_PATH)?;
    let dylint_toml = read_required(&root, DYLINT_CONFIG_PATH)?;
    let installed_hook_path = installed_hook_path(&root)?;
    let installed_hook_text = read_optional(&installed_hook_path)?;
    let installed_hook = match installed_hook_text.as_deref() {
        Some(text) => InstalledHook::Present { text },
        None => InstalledHook::Missing,
    };

    let outcome = evaluate(GuardRequest {
        pre_commit_config: &pre_commit_config,
        dylint_toml: &dylint_toml,
        installed_hook,
        expected: ExpectedRails::default(),
    });

    if outcome.valid {
        println!("octet pre-commit rails ok");
        return Ok(());
    }

    for finding in &outcome.findings {
        eprintln!("{}: {}", finding.code.as_str(), finding.message);
        eprintln!("  fix: {}", finding.action);
    }
    Err(format!(
        "octet pre-commit rails drift detected: {} issue(s)",
        outcome.findings.len()
    ))
}

fn repo_root() -> Result<std::path::PathBuf, String> {
    if let Some(root) = std::env::var_os(ROOT_ENV) {
        return Ok(std::path::PathBuf::from(root));
    }
    seaglass_script_tools::paths::current_repo_root().map_err(|err| err.to_string())
}

fn read_required(root: &std::path::Path, relative: &str) -> Result<String, String> {
    let path = root.join(relative);
    std::fs::read_to_string(&path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))
}

fn installed_hook_path(root: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let git_admin = root.join(GIT_ADMIN_PATH);
    if git_admin.is_dir() {
        return Ok(git_admin.join(INSTALLED_HOOK_SUFFIX));
    }
    let pointer = read_required(root, GIT_ADMIN_PATH)?;
    let gitdir_text = pointer
        .trim()
        .strip_prefix(GITDIR_PREFIX)
        .ok_or_else(|| format!("{} is not a gitdir pointer", git_admin.display()))?
        .trim();
    let gitdir = std::path::PathBuf::from(gitdir_text);
    let common_dir = gitdir
        .parent()
        .and_then(std::path::Path::parent)
        .ok_or_else(|| format!("cannot resolve common Git directory from {gitdir_text}"))?;
    Ok(common_dir.join(INSTALLED_HOOK_SUFFIX))
}

fn read_optional(path: &std::path::Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(format!("failed to read {}: {err}", path.display())),
    }
}
