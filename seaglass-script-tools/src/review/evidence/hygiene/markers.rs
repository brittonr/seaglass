pub(super) const REQUIRED_DOC: &[&str] = &[
    "Path classification",
    "unrelated-preserved",
    "question, inspected evidence, owner, decision, and next action",
    "Self-contained review evidence",
    "command banner",
    "exit_code=0",
    "Saved rail evidence and reruns",
    "Do not call saved evidence `latest`",
    "Repo-level completion rail",
    "does not close unrelated task-specific requirements",
    "## Task proof map",
    "completion rail is repo-level only",
    "must not be the sole proof",
    "Connector hardening boundary",
    "non-promoting by default",
];

pub(super) const REQUIRED_INDEX: &[&str] = &[
    "## Evidence paths",
    "## Review decision",
    "Cairn validate",
    "Proposal gate",
    "Design gate",
    "Tasks gate",
    "Diff hygiene",
    "exit_code=0",
];

pub(super) const RAIL: &[&str] = &[
    "Saved Seaglass pipeline examples",
    "Required Seaglass pipeline examples",
    "Required Seaglass rail",
];

pub(super) const FORBIDDEN_INDEX: &[&str] = &["latest rail", "latest run", "latest evidence"];
pub(super) const AUTORESEARCH: &str = "autoresearch.jsonl";
pub(super) const CHECKED_TASK_SECTION: &str = "## Checked task excerpt";
pub(super) const TASK_PROOF_MAP_SECTION: &str = "## Task proof map";
pub(super) const NEXT_MARKDOWN_SECTION: &str = "\n## ";
pub(super) const CHECKED_TASK_PREFIX: &str = "- [x]";
pub(super) const TASK_REQUIREMENT: &str = "r[";
pub(super) const TASK_PROOF_EVIDENCE: &str = "evidence=";
pub(super) const COMPLETION_RAIL_SCOPE: &str = "completion rail is repo-level only";

pub(super) const COMPLETION_RAIL_PROOF: &[&str] = &[
    "required-pipeline-examples",
    "completion rail",
    "seaglass pipeline examples",
];

pub(super) const NON_RAIL_PROOF: &[&str] = &[
    "unit-tests",
    "check.log",
    "verification.md",
    "scaffold-gates",
    "production",
    "blocker",
];

pub(super) const AUTORESEARCH_REQUIRED: &[&str] = &[
    "unrelated experiment-ledger",
    "owner",
    "next action",
    "not claimed as part of this cairn scaffold",
];
