use super::*;

pub(super) fn parse(checkpoint: &str) -> Result<Facts> {
    debug_assert!(!TARGET_COMMIT_PREFIX.is_empty());
    debug_assert!(!RESULT_PREFIX.is_empty());

    let mut facts = Facts::default();
    let mut pending_command: Option<String> = None;

    for line in checkpoint.lines() {
        let trimmed = line.trim();
        if should_skip_line(trimmed) {
            continue;
        }
        apply_line(trimmed, &mut facts, &mut pending_command)?;
    }

    require_no_pending_command(pending_command)?;
    Ok(facts)
}

fn should_skip_line(line: &str) -> bool {
    line.is_empty() || line.starts_with(COMMENT_PREFIX)
}

fn apply_line(line: &str, facts: &mut Facts, pending_command: &mut Option<String>) -> Result<()> {
    debug_assert!(!line.is_empty());
    debug_assert!(!COMMAND_PREFIX.is_empty());

    if apply_header_field(line, facts) {
        return Ok(());
    }
    if apply_worktree_field(line, facts) {
        return Ok(());
    }
    if apply_command_field(line, facts, pending_command)? {
        return Ok(());
    }
    apply_decision_field(line, facts);
    Ok(())
}

fn apply_header_field(line: &str, facts: &mut Facts) -> bool {
    debug_assert!(!TARGET_COMMIT_PREFIX.is_empty());
    debug_assert!(!SUCCESSOR_CHECKPOINT_PREFIX.is_empty());

    if let Some(value) = line.strip_prefix(TARGET_COMMIT_PREFIX).map(str::trim) {
        facts.target_commit = value.to_string();
        return true;
    }
    if let Some(value) = line.strip_prefix(QUESTION_PREFIX).map(str::trim) {
        facts.question = value.to_string();
        return true;
    }
    if let Some(value) = line.strip_prefix(INSPECTED_EVIDENCE_PREFIX).map(str::trim) {
        facts.inspected_evidence = parse_list(value);
        return true;
    }
    if let Some(value) = line
        .strip_prefix(SUCCESSOR_CHECKPOINT_PREFIX)
        .map(str::trim)
    {
        facts.successor_checkpoint = value.to_string();
        return true;
    }
    if let Some(value) = line.strip_prefix(VERIFICATION_TREE_PREFIX).map(str::trim) {
        facts.verification_tree = value.to_string();
        return true;
    }
    false
}

fn apply_worktree_field(line: &str, facts: &mut Facts) -> bool {
    debug_assert!(!GIT_STATUS_PREFIX.is_empty());
    debug_assert!(!EXCLUDED_DIRTY_PREFIX.is_empty());

    if let Some(value) = line.strip_prefix(GIT_STATUS_PREFIX).map(str::trim) {
        facts.git_status = parse_list(value);
        return true;
    }
    if let Some(value) = line.strip_prefix(DIRTY_REVIEW_SCOPE_PREFIX).map(str::trim) {
        facts.dirty_review_scope_paths = parse_list(value);
        return true;
    }
    if let Some(value) = line.strip_prefix(EXCLUDED_DIRTY_PREFIX).map(str::trim) {
        facts.excluded_dirty_paths = parse_list(value);
        return true;
    }
    false
}

fn apply_command_field(
    line: &str,
    facts: &mut Facts,
    pending_command: &mut Option<String>,
) -> Result<bool> {
    debug_assert!(!COMMAND_PREFIX.is_empty());
    debug_assert!(!RESULT_PREFIX.is_empty());

    if let Some(value) = line.strip_prefix(COMMAND_PREFIX).map(str::trim) {
        *pending_command = Some(value.to_string());
        return Ok(true);
    }
    if let Some(value) = line.strip_prefix(RESULT_PREFIX).map(str::trim) {
        let Some(command) = pending_command.take() else {
            return Err(Error::InvalidField {
                field: RESULT_PREFIX,
                message: "result must follow a command".to_string(),
            });
        };
        facts.commands.push(CommandResult {
            command,
            result: value.to_string(),
        });
        return Ok(true);
    }
    Ok(false)
}

fn apply_decision_field(line: &str, facts: &mut Facts) {
    if let Some(value) = line.strip_prefix(ORACLE_DECISION_PREFIX).map(str::trim) {
        facts.oracle_decision = value.to_string();
        return;
    }
    if let Some(value) = line.strip_prefix(OWNER_PREFIX).map(str::trim) {
        facts.owner = value.to_string();
        return;
    }
    if let Some(value) = line.strip_prefix(NEXT_ACTION_PREFIX).map(str::trim) {
        facts.next_action = value.to_string();
    }
}

fn require_no_pending_command(pending_command: Option<String>) -> Result<()> {
    if pending_command.is_some() {
        return Err(Error::MissingField {
            field: RESULT_PREFIX,
        });
    }
    Ok(())
}

fn parse_list(value: &str) -> Vec<String> {
    let normalized = value.trim();
    if normalized.eq_ignore_ascii_case(NONE_VALUE) || normalized == "[]" {
        return Vec::new();
    }
    normalized
        .split('|')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}
