const POLICY_PATH: &str = "docs/clean-head-verification-checkpoint.ncl";
const TARGET_COMMIT_PREFIX: &str = "target_commit:";
const QUESTION_PREFIX: &str = "question:";
const INSPECTED_EVIDENCE_PREFIX: &str = "inspected_evidence:";
const SUCCESSOR_CHECKPOINT_PREFIX: &str = "successor_checkpoint:";
const VERIFICATION_TREE_PREFIX: &str = "verification_tree:";
const GIT_STATUS_PREFIX: &str = "git_status:";
const DIRTY_REVIEW_SCOPE_PREFIX: &str = "dirty_review_scope_paths:";
const EXCLUDED_DIRTY_PREFIX: &str = "excluded_dirty_paths:";
const COMMAND_PREFIX: &str = "command:";
const RESULT_PREFIX: &str = "result:";
const ORACLE_DECISION_PREFIX: &str = "oracle_decision:";
const OWNER_PREFIX: &str = "owner:";
const NEXT_ACTION_PREFIX: &str = "next_action:";
const NONE_VALUE: &str = "none";
const CLEAN_HEAD_TREE: &str = "clean-head";
const ISOLATED_WORKTREE_TREE: &str = "isolated-worktree";
const DIRTY_WORKING_TREE: &str = "dirty-working-tree";
const PATH_REASON_SEPARATOR: &str = " -- ";
const COMMENT_PREFIX: char = '#';
const SHORT_COMMIT_LENGTH: &str = "9";
const MAX_SUCCESSOR_DEPTH: usize = 16;
const SUCCESS_MESSAGE: &str = "clean-head verification checkpoint valid";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Facts {
    target_commit: String,
    question: String,
    inspected_evidence: Vec<String>,
    successor_checkpoint: String,
    verification_tree: String,
    git_status: Vec<String>,
    dirty_review_scope_paths: Vec<String>,
    excluded_dirty_paths: Vec<String>,
    commands: Vec<CommandResult>,
    oracle_decision: String,
    owner: String,
    next_action: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CommandResult {
    command: String,
    result: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("clean-head checkpoint missing field: {field}")]
    MissingField { field: &'static str },
    #[error("clean-head checkpoint invalid field {field}: {message}")]
    InvalidField {
        field: &'static str,
        message: String,
    },
    #[error("clean-head checkpoint policy missing token: {token}")]
    MissingPolicyToken { token: &'static str },
    #[error("failed to read current git HEAD: {source}")]
    HeadRevisionIo { source: std::io::Error },
    #[error("failed to read current git HEAD: {message}")]
    HeadRevisionExit { message: String },
}

type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Valid,
}

pub fn run_check(
    repo_root: &std::path::Path,
    checkpoint_path: &std::path::Path,
) -> Result<Outcome> {
    let policy = read_required_file(repo_root.join(POLICY_PATH))?;
    validate_policy_text(&policy)?;

    let checkpoint = read_required_file(checkpoint_path)?;
    validate_text(&checkpoint)?;

    println!("{SUCCESS_MESSAGE}: {}", checkpoint_path.display());
    Ok(Outcome::Valid)
}

pub fn run_current(
    repo_root: &std::path::Path,
    checkpoint_path: &std::path::Path,
) -> Result<Outcome> {
    let policy = read_required_file(repo_root.join(POLICY_PATH))?;
    validate_policy_text(&policy)?;

    let current_head = read_revision(repo_root)?;
    validate_path(repo_root, checkpoint_path, &current_head)?;

    println!("{SUCCESS_MESSAGE}: {}", checkpoint_path.display());
    Ok(Outcome::Valid)
}

fn read_required_file(path: impl AsRef<std::path::Path>) -> Result<String> {
    let path_ref = path.as_ref();
    std::fs::read_to_string(path_ref).map_err(|source| Error::ReadFile {
        path: path_ref.display().to_string(),
        source,
    })
}

fn read_revision(repo_root: &std::path::Path) -> Result<String> {
    let output = std::process::Command::new("git")
        .current_dir(repo_root)
        .args([
            "rev-parse",
            &format!("--short={SHORT_COMMIT_LENGTH}"),
            "HEAD",
        ])
        .output()
        .map_err(|source| Error::HeadRevisionIo { source })?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(Error::HeadRevisionExit { message });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn validate_policy_text(policy: &str) -> Result<()> {
    debug_assert!(!policy.trim().is_empty());
    debug_assert!(!TARGET_COMMIT_PREFIX.is_empty());

    for token in [
        TARGET_COMMIT_PREFIX,
        QUESTION_PREFIX,
        INSPECTED_EVIDENCE_PREFIX,
        SUCCESSOR_CHECKPOINT_PREFIX,
        VERIFICATION_TREE_PREFIX,
        GIT_STATUS_PREFIX,
        DIRTY_REVIEW_SCOPE_PREFIX,
        EXCLUDED_DIRTY_PREFIX,
        COMMAND_PREFIX,
        RESULT_PREFIX,
        ORACLE_DECISION_PREFIX,
        OWNER_PREFIX,
        NEXT_ACTION_PREFIX,
    ] {
        if !policy.contains(token.trim_end_matches(':')) {
            return Err(Error::MissingPolicyToken { token });
        }
    }
    Ok(())
}

fn validate_text(checkpoint: &str) -> Result<()> {
    let facts = fields::parse(checkpoint)?;
    checks::validate_facts(&facts)
}

#[cfg(test)]
fn validate_text_for(checkpoint: &str, current_head: impl AsRef<str>) -> Result<()> {
    let facts = fields::parse(checkpoint)?;
    checks::validate_facts(&facts)?;
    checks::current_target_without_successor(&facts, current_head.as_ref())
}

fn validate_path(
    repo_root: &std::path::Path,
    checkpoint_path: &std::path::Path,
    current_head: &str,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!checkpoint_path.as_os_str().is_empty());

    if current_head.trim().is_empty() || current_head.eq_ignore_ascii_case(NONE_VALUE) {
        return Err(Error::MissingField {
            field: TARGET_COMMIT_PREFIX,
        });
    }
    let mut current_path = checkpoint_path.to_path_buf();
    let mut visited_paths = Vec::with_capacity(MAX_SUCCESSOR_DEPTH);

    for _depth in 0..MAX_SUCCESSOR_DEPTH {
        let resolved_path = resolve_path(repo_root, &current_path);
        if visited_paths
            .iter()
            .any(|visited| visited == &resolved_path)
        {
            return Err(Error::InvalidField {
                field: SUCCESSOR_CHECKPOINT_PREFIX,
                message: format!(
                    "successor checkpoint cycle detected at {}",
                    resolved_path.display()
                ),
            });
        }
        visited_paths.push(resolved_path.clone());

        let checkpoint = read_required_file(&resolved_path)?;
        let facts = fields::parse(&checkpoint)?;
        checks::validate_facts(&facts)?;
        if facts.target_commit == current_head {
            return Ok(());
        }
        current_path = successor_path(&facts, current_head)?;
    }

    Err(Error::InvalidField {
        field: SUCCESSOR_CHECKPOINT_PREFIX,
        message: format!("successor chain exceeded {MAX_SUCCESSOR_DEPTH} checkpoints"),
    })
}

fn resolve_path(
    repo_root: &std::path::Path,
    checkpoint_path: &std::path::Path,
) -> std::path::PathBuf {
    if checkpoint_path.is_absolute() {
        checkpoint_path.to_path_buf()
    } else {
        repo_root.join(checkpoint_path)
    }
}

fn successor_path(facts: &Facts, current_head: &str) -> Result<std::path::PathBuf> {
    if facts.successor_checkpoint.trim().is_empty()
        || facts.successor_checkpoint.eq_ignore_ascii_case(NONE_VALUE)
    {
        return Err(checks::stale_target_error(facts, current_head));
    }
    Ok(std::path::PathBuf::from(facts.successor_checkpoint.trim()))
}

#[path = "checkpoint/checks.rs"]
mod checks;
#[path = "checkpoint/fields.rs"]
mod fields;

#[cfg(test)]
#[path = "checkpoint/tests.rs"]
mod tests;
