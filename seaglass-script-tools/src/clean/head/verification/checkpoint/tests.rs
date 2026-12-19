use super::*;

const VALID_CLEAN_CHECKPOINT: &str = r#"
target_commit: abc1234
question: Does the clean fixture checkpoint satisfy the completion rail contract?
inspected_evidence: pueue task 1 | target/nextest/fixture.log
successor_checkpoint: none
verification_tree: clean-head
git_status: M unrelated.txt | ?? scratch.log
dirty_review_scope_paths: none
excluded_dirty_paths: unrelated.txt -- outside claim scope | scratch.log -- generated scratch
command: env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run -p seaglass-nickel --test fixture_contracts all_example_pipeline_fixtures_pass_contract
result: pass 1 passed, 4 skipped
oracle_decision: none
owner: none
next_action: none
"#;

const VALID_DIRTY_CHECKPOINT: &str = r#"
target_commit: abc1234
question: Does the dirty fixture checkpoint explicitly scope dirty reviewed paths?
inspected_evidence: pueue task 2 | target/nextest/dirty.log
successor_checkpoint: none
verification_tree: dirty-working-tree
git_status: M src/lib.rs
dirty_review_scope_paths: src/lib.rs
excluded_dirty_paths: none
command: cargo test -p example
result: pass
oracle_decision: dirty path intentionally included in verified scope
owner: seaglass maintainer
next_action: commit dirty path before final clean claim
"#;

#[test]
fn accepts_with_excluded_dirty_paths() -> Result<()> {
    validate_text(VALID_CLEAN_CHECKPOINT)
}

#[test]
fn accepts_dirty_with_oracle_decision() -> Result<()> {
    validate_text(VALID_DIRTY_CHECKPOINT)
}

#[test]
fn rejects_missing_question() {
    let checkpoint = VALID_CLEAN_CHECKPOINT.replace(
        "question: Does the clean fixture checkpoint satisfy the completion rail contract?\n",
        "",
    );

    let error = validate_text(&checkpoint).expect_err("question is required");

    assert!(matches!(
        error,
        Error::MissingField {
            field: QUESTION_PREFIX,
        }
    ));
}

#[test]
fn rejects_missing_inspected_evidence() {
    let checkpoint = VALID_CLEAN_CHECKPOINT.replace(
        "inspected_evidence: pueue task 1 | target/nextest/fixture.log",
        "inspected_evidence: none",
    );

    let error = validate_text(&checkpoint).expect_err("inspected evidence is required");

    assert!(matches!(
        error,
        Error::MissingField {
            field: INSPECTED_EVIDENCE_PREFIX,
        }
    ));
}

#[test]
fn rejects_stale_target_without_successor() {
    let error = validate_text_for(VALID_CLEAN_CHECKPOINT, "def5678")
        .expect_err("stale target commit must fail current-head validation");

    assert!(matches!(
        error,
        Error::InvalidField {
            field: TARGET_COMMIT_PREFIX,
            ..
        }
    ));
}

#[test]
fn rejects_stale_target_with_missing_successor_file() {
    let temp = tempfile::tempdir().expect("tempdir");
    let checkpoint = VALID_CLEAN_CHECKPOINT.replace(
        "successor_checkpoint: none",
        "successor_checkpoint: missing-successor.md",
    );
    std::fs::write(temp.path().join("root.md"), checkpoint).expect("write checkpoint");

    let error = validate_path(temp.path(), std::path::Path::new("root.md"), "def5678")
        .expect_err("missing successor must fail");

    assert!(matches!(error, Error::ReadFile { .. }));
}

#[test]
fn rejects_self_successor() {
    let temp = tempfile::tempdir().expect("tempdir");
    let checkpoint = VALID_CLEAN_CHECKPOINT.replace(
        "successor_checkpoint: none",
        "successor_checkpoint: root.md",
    );
    std::fs::write(temp.path().join("root.md"), checkpoint).expect("write checkpoint");

    let error = validate_path(temp.path(), std::path::Path::new("root.md"), "def5678")
        .expect_err("self successor must fail");

    assert!(matches!(
        error,
        Error::InvalidField {
            field: SUCCESSOR_CHECKPOINT_PREFIX,
            ..
        }
    ));
}

#[test]
fn rejects_successor_cycle() {
    let temp = tempfile::tempdir().expect("tempdir");
    let first = VALID_CLEAN_CHECKPOINT.replace(
        "successor_checkpoint: none",
        "successor_checkpoint: second.md",
    );
    let second = VALID_CLEAN_CHECKPOINT
        .replace("target_commit: abc1234", "target_commit: old5678")
        .replace(
            "successor_checkpoint: none",
            "successor_checkpoint: root.md",
        );
    std::fs::write(temp.path().join("root.md"), first).expect("write first checkpoint");
    std::fs::write(temp.path().join("second.md"), second).expect("write second checkpoint");

    let error = validate_path(temp.path(), std::path::Path::new("root.md"), "def5678")
        .expect_err("successor cycle must fail");

    assert!(matches!(
        &error,
        Error::InvalidField {
            field: SUCCESSOR_CHECKPOINT_PREFIX,
            ..
        }
    ));
    assert!(error.to_string().contains("successor checkpoint cycle"));
}

#[test]
fn accepts_stale_target_with_successor_targeting_current() -> Result<()> {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = VALID_CLEAN_CHECKPOINT.replace(
        "successor_checkpoint: none",
        "successor_checkpoint: current-head.md",
    );
    let successor =
        VALID_CLEAN_CHECKPOINT.replace("target_commit: abc1234", "target_commit: def5678");
    std::fs::write(temp.path().join("root.md"), root).expect("write root checkpoint");
    std::fs::write(temp.path().join("current-head.md"), successor)
        .expect("write successor checkpoint");

    validate_path(temp.path(), std::path::Path::new("root.md"), "def5678")
}

#[test]
fn accepts_current_target_without_successor() -> Result<()> {
    validate_text_for(VALID_CLEAN_CHECKPOINT, "abc1234")
}

#[test]
fn rejects_dirty_scope_without_oracle_decision() {
    let checkpoint = VALID_DIRTY_CHECKPOINT
        .replace(
            "oracle_decision: dirty path intentionally included in verified scope",
            "oracle_decision: none",
        )
        .replace("owner: seaglass maintainer", "owner: none");

    let error =
        validate_text(&checkpoint).expect_err("dirty review-scope paths need oracle decision");

    assert!(matches!(
        error,
        Error::InvalidField {
            field: DIRTY_REVIEW_SCOPE_PREFIX,
            ..
        }
    ));
}

#[test]
fn rejects_excluded_dirty_path_without_reason() {
    let checkpoint = VALID_CLEAN_CHECKPOINT.replace(
            "excluded_dirty_paths: unrelated.txt -- outside claim scope | scratch.log -- generated scratch",
            "excluded_dirty_paths: unrelated.txt",
        );

    let error = validate_text(&checkpoint).expect_err("excluded dirty paths need reasons");

    assert!(matches!(
        error,
        Error::InvalidField {
            field: EXCLUDED_DIRTY_PREFIX,
            ..
        }
    ));
}
