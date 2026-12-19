const VALID_INDEX: &str = "\
# Review index: demo\n\
\n\
## Evidence paths\n\
\n\
- Saved Seaglass pipeline examples rail: `evidence/required-pipeline-examples.log`\n\
\n\
## Cairn validate excerpt\n\
Cairn validate\n\
exit_code=0\n\
\n\
## Proposal gate excerpt\n\
Proposal gate\n\
exit_code=0\n\
\n\
## Design gate excerpt\n\
Design gate\n\
exit_code=0\n\
\n\
## Tasks gate excerpt\n\
Tasks gate\n\
exit_code=0\n\
\n\
## Diff hygiene excerpt\n\
Diff hygiene\n\
exit_code=0\n\
\n\
## Review decision\n\
- Scaffold is reviewable.\n";

#[test]
fn valid_index_passes() {
    let path = std::path::Path::new("review-index.md");
    assert!(check_index_text(path, VALID_INDEX).is_ok());
}

#[test]
fn missing_exit_code_fails() {
    let path = std::path::Path::new("review-index.md");
    let invalid = VALID_INDEX.replace("exit_code=0", "exit_code_missing");
    let error = check_index_text(path, &invalid);
    assert!(matches!(
        error,
        Err(super::Error::MissingReviewIndexMarker { .. })
    ));
}

#[test]
fn latest_claim_fails() {
    let path = std::path::Path::new("review-index.md");
    let invalid = VALID_INDEX.replace("Scaffold is reviewable.", "latest rail is reviewable.");
    let error = check_index_text(path, &invalid);
    assert!(matches!(
        error,
        Err(super::Error::ForbiddenReviewIndexMarker { .. })
    ));
}

#[test]
fn checked_tasks_with_non_rail_task_proof_pass() {
    let path = std::path::Path::new("review-index.md");
    let valid = format!(
        "{VALID_INDEX}\n## Checked task excerpt\n\n- [x] Implement task. r[testing.demo]\n\n## Task proof map\n\nCompletion rail is repo-level only.\n- r[testing.demo]: evidence=evidence/implementation/review-evidence-hygiene-unit-tests.log\n"
    );
    assert!(check_index_text(path, &valid).is_ok());
}

#[test]
fn checked_tasks_require_task_proof_map() {
    let path = std::path::Path::new("review-index.md");
    let invalid = format!(
        "{VALID_INDEX}\n## Checked task excerpt\n\n- [x] Implement task. r[testing.demo]\n"
    );
    let error = check_index_text(path, &invalid);
    assert!(matches!(
        error,
        Err(super::Error::MissingTaskProofMap { .. })
    ));
}

#[test]
fn completion_rail_only_task_proof_fails() {
    let path = std::path::Path::new("review-index.md");
    let invalid = format!(
        "{VALID_INDEX}\n## Checked task excerpt\n\n- [x] Implement task. r[testing.demo]\n\n## Task proof map\n\nCompletion rail is repo-level only.\n- r[testing.demo]: evidence=evidence/required-pipeline-examples.log\n"
    );
    let error = check_index_text(path, &invalid);
    assert!(matches!(
        error,
        Err(super::Error::CompletionRailOnlyTaskProof { .. })
    ));
}

#[test]
fn autoresearch_checkpoint_markers_pass() {
    let path = std::path::Path::new("review-index.md");
    let valid = format!(
        "{VALID_INDEX}\nautoresearch.jsonl unrelated experiment-ledger owner next action not claimed as part of this Cairn scaffold\n"
    );
    assert!(check_index_text(path, &valid).is_ok());
}

#[test]
fn autoresearch_reference_requires_checkpoint_markers() {
    let path = std::path::Path::new("review-index.md");
    let invalid = format!("{VALID_INDEX}\nautoresearch.jsonl\n");
    let error = check_index_text(path, &invalid);
    assert!(matches!(
        error,
        Err(super::Error::MissingAutoresearchCheckpointMarker { .. })
    ));
}

fn check_index_text(path: &std::path::Path, content: &str) -> Result<(), super::Error> {
    super::check_index_content(path, content)
}
