use super::*;

pub(super) fn validate_facts(facts: &Facts) -> Result<()> {
    debug_assert!(!TARGET_COMMIT_PREFIX.is_empty());
    debug_assert!(!COMMAND_PREFIX.is_empty());

    require_non_empty(RequiredField {
        field: TARGET_COMMIT_PREFIX,
        value: &facts.target_commit,
    })?;
    require_non_empty(RequiredField {
        field: QUESTION_PREFIX,
        value: &facts.question,
    })?;
    if facts.inspected_evidence.is_empty() {
        return Err(Error::MissingField {
            field: INSPECTED_EVIDENCE_PREFIX,
        });
    }
    require_non_empty(RequiredField {
        field: VERIFICATION_TREE_PREFIX,
        value: &facts.verification_tree,
    })?;
    require_known_tree(&facts.verification_tree)?;
    if facts.git_status.is_empty() {
        return Err(Error::MissingField {
            field: GIT_STATUS_PREFIX,
        });
    }
    if facts.commands.is_empty() {
        return Err(Error::MissingField {
            field: COMMAND_PREFIX,
        });
    }
    for command in &facts.commands {
        require_non_empty(RequiredField {
            field: COMMAND_PREFIX,
            value: &command.command,
        })?;
        require_non_empty(RequiredField {
            field: RESULT_PREFIX,
            value: &command.result,
        })?;
    }
    for excluded_path in &facts.excluded_dirty_paths {
        if !excluded_path.contains(PATH_REASON_SEPARATOR) {
            return Err(Error::InvalidField {
                field: EXCLUDED_DIRTY_PREFIX,
                message: format!(
                    "excluded dirty path must include '{PATH_REASON_SEPARATOR}' reason: {excluded_path}"
                ),
            });
        }
    }
    validate_dirty_scope_decision(facts)
}

#[cfg(test)]
pub(super) fn current_target_without_successor(facts: &Facts, current_head: &str) -> Result<()> {
    require_non_empty(RequiredField {
        field: TARGET_COMMIT_PREFIX,
        value: current_head,
    })?;
    if facts.target_commit == current_head {
        Ok(())
    } else {
        Err(stale_target_error(facts, current_head))
    }
}

pub(super) fn stale_target_error(facts: &Facts, current_head: &str) -> Error {
    Error::InvalidField {
        field: TARGET_COMMIT_PREFIX,
        message: format!(
            "target_commit {} does not match current HEAD {current_head}; set {SUCCESSOR_CHECKPOINT_PREFIX} to the newer checkpoint that covers current HEAD",
            facts.target_commit
        ),
    }
}

struct RequiredField<'a> {
    field: &'static str,
    value: &'a str,
}

fn require_non_empty(required: RequiredField<'_>) -> Result<()> {
    if value_is_missing(required.value) {
        return Err(Error::MissingField {
            field: required.field,
        });
    }
    Ok(())
}

fn value_is_missing(value: &str) -> bool {
    value.trim().is_empty() || value.trim().eq_ignore_ascii_case(NONE_VALUE)
}

fn require_known_tree(tree: &str) -> Result<()> {
    if matches!(
        tree,
        CLEAN_HEAD_TREE | ISOLATED_WORKTREE_TREE | DIRTY_WORKING_TREE
    ) {
        Ok(())
    } else {
        Err(Error::InvalidField {
            field: VERIFICATION_TREE_PREFIX,
            message: format!(
                "expected one of {CLEAN_HEAD_TREE}, {ISOLATED_WORKTREE_TREE}, {DIRTY_WORKING_TREE}"
            ),
        })
    }
}

fn validate_dirty_scope_decision(facts: &Facts) -> Result<()> {
    debug_assert!(!DIRTY_REVIEW_SCOPE_PREFIX.is_empty());
    debug_assert!(!NONE_VALUE.is_empty());

    if facts.dirty_review_scope_paths.is_empty() {
        return Ok(());
    }
    if matches!(
        facts.verification_tree.as_str(),
        CLEAN_HEAD_TREE | ISOLATED_WORKTREE_TREE
    ) {
        return Ok(());
    }
    if dirty_scope_decision_is_incomplete(facts) {
        return Err(Error::InvalidField {
            field: DIRTY_REVIEW_SCOPE_PREFIX,
            message: "dirty review-scope paths require oracle_decision, owner, and next_action unless verification ran in a clean tree".to_string(),
        });
    }
    Ok(())
}

fn dirty_scope_decision_is_incomplete(facts: &Facts) -> bool {
    missing_dirty_scope_decision_value(&facts.oracle_decision)
        || missing_dirty_scope_decision_value(&facts.owner)
        || missing_dirty_scope_decision_value(&facts.next_action)
}

fn missing_dirty_scope_decision_value(value: &str) -> bool {
    value.trim().is_empty() || value.eq_ignore_ascii_case(NONE_VALUE)
}
