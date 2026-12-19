use std::collections::BTreeMap;

const DRY_RUN_MODE: &str = "dry-run";
const ASSISTED_MODE: &str = "assisted";
const STOP_DIRTY_TREE: &str = "dirty-tree";
const STOP_ACTIVE_CAIRN_CHANGE: &str = "active-cairn-change";
const STOP_UNSUPPORTED_MODE: &str = "unsupported-mode";
const STOP_NO_CANDIDATE: &str = "no-candidate";
const READY_STATUS: &str = "ready";
const STOPPED_STATUS: &str = "stopped";
const PACKET_EXTENSION: &str = ".md";
const PACKET_SEPARATOR: char = '_';
const FINDING_INCREMENT: u32 = 1;
const ASSISTED_PROPOSAL: &str = "proposal.md";
const ASSISTED_DESIGN: &str = "design.md";
const ASSISTED_TASKS: &str = "tasks.md";
const ASSISTED_SPEC: &str = "spec.md";
const VALIDATION_AUTHORITIES: [&str; 5] = [
    "cargo",
    "nextest",
    "Tiger Style",
    "Cairn",
    "repo-owned checker binaries",
];

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
pub struct AdvisoryPolicy {
    pub version: String,
    pub generated_artifact: String,
    pub default_report: String,
    pub default_packet_dir: String,
    pub max_candidates: usize,
    pub max_packet_findings: usize,
    pub vibethinker: VibeThinkerPolicy,
    #[serde(rename = "loop")]
    pub loop_policy: LoopPolicy,
    pub rules: Vec<RuleWeight>,
    pub candidate_sources: Vec<CandidateSource>,
}

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
pub struct VibeThinkerPolicy {
    pub max_tokens: usize,
    pub base_task: String,
    pub output_contract: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
pub struct LoopPolicy {
    pub default_mode: String,
    pub default_max_iterations: usize,
    pub max_iterations_limit: usize,
    pub receipt_dir: String,
    pub assisted_output_dir: String,
    pub assisted_slug_prefix: String,
    pub no_push_default: bool,
    pub stop_conditions: Vec<StopCondition>,
}

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
pub struct StopCondition {
    pub id: String,
    pub severity: String,
    pub rationale: String,
}

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
pub struct RuleWeight {
    pub id: String,
    pub score: u32,
    pub severity: String,
    pub rationale: String,
    pub packet_focus: String,
}

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
pub struct CandidateSource {
    pub id: String,
    pub title: String,
    pub path: String,
    pub rule_id: String,
    pub trigger_markers: Vec<String>,
    pub context_markers: Vec<String>,
    pub focus: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositorySnapshot {
    pub dirty_status: String,
    pub active_cairn_changes: Vec<String>,
    pub documents: Vec<DocumentSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSnapshot {
    pub path: String,
    pub text: String,
}

#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq)]
pub struct ReviewReceipt {
    pub status: String,
    pub mode: String,
    pub stop_reason: Option<String>,
    pub candidate_count: usize,
    pub selected_candidate: Option<String>,
    pub report_path: String,
    pub packet_dir: String,
    pub packet_files: Vec<String>,
    pub assisted_change_slug: Option<String>,
    pub assisted_output_dir: Option<String>,
    pub assisted_files: Vec<String>,
    pub advisory_only: bool,
    pub validation_authority: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewArtifacts {
    pub candidates: Vec<Candidate>,
    pub report: String,
    pub packets: Vec<PacketArtifact>,
    pub assisted_plan: Option<AssistedPlan>,
    pub receipt: ReviewReceipt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssistedPlan {
    pub slug: String,
    pub output_dir: String,
    pub files: Vec<AssistedDraftFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssistedDraftFile {
    pub relative_path: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    pub title: String,
    pub path: String,
    pub score: u32,
    pub findings: Vec<Finding>,
    pub focus: String,
    pub packet_focus: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule_id: String,
    pub score: u32,
    pub severity: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketArtifact {
    pub file_name: String,
    pub content: String,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReviewError {
    #[error("invalid advisory review policy: {0}")]
    InvalidPolicy(String),
    #[error("candidate source {source_id} references unknown rule {rule_id}")]
    UnknownRule { source_id: String, rule_id: String },
}

pub fn parse_policy(text: &str) -> Result<AdvisoryPolicy, serde_json::Error> {
    serde_json::from_str(text)
}

// r[impl advisory-review.policy-backed-candidates]
pub fn build_artifacts(
    policy: &AdvisoryPolicy,
    snapshot: &RepositorySnapshot,
    mode: &str,
    report_path: &str,
    packet_dir: &str,
) -> Result<ReviewArtifacts, ReviewError> {
    validate_policy(policy)?;
    let candidates = scan_candidates(policy, snapshot)?;
    let stop_reason = stop_reason(snapshot, mode, &candidates);
    let selected_candidate = selected_candidate_id(&stop_reason, &candidates);
    let report = render_report(policy, snapshot, mode, &candidates, stop_reason.as_deref());
    let assisted_plan = assisted_plan(policy, mode, stop_reason.as_deref(), &candidates);
    let packets = render_packets(policy, &candidates);
    let packet_files = packets
        .iter()
        .map(|packet| packet.file_name.clone())
        .collect::<Vec<_>>();
    let assisted_files = assisted_plan
        .as_ref()
        .map(|plan| {
            plan.files
                .iter()
                .map(|file| format!("{}/{}", plan.output_dir, file.relative_path))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let receipt = ReviewReceipt {
        status: receipt_status(stop_reason.as_deref()).to_owned(),
        mode: mode.to_owned(),
        stop_reason,
        candidate_count: candidates.len(),
        selected_candidate,
        report_path: report_path.to_owned(),
        packet_dir: packet_dir.to_owned(),
        packet_files,
        assisted_change_slug: assisted_plan.as_ref().map(|plan| plan.slug.clone()),
        assisted_output_dir: assisted_plan.as_ref().map(|plan| plan.output_dir.clone()),
        assisted_files,
        advisory_only: true,
        validation_authority: VALIDATION_AUTHORITIES
            .iter()
            .map(|authority| (*authority).to_owned())
            .collect(),
    };

    Ok(ReviewArtifacts {
        candidates,
        report,
        packets,
        assisted_plan,
        receipt,
    })
}

fn validate_policy(policy: &AdvisoryPolicy) -> Result<(), ReviewError> {
    if policy.max_candidates == 0 {
        return Err(ReviewError::InvalidPolicy(
            "max_candidates must be positive".to_owned(),
        ));
    }
    if policy.max_packet_findings == 0 {
        return Err(ReviewError::InvalidPolicy(
            "max_packet_findings must be positive".to_owned(),
        ));
    }
    if policy.vibethinker.output_contract.is_empty() {
        return Err(ReviewError::InvalidPolicy(
            "vibethinker.output_contract must not be empty".to_owned(),
        ));
    }
    if policy.loop_policy.assisted_output_dir.trim().is_empty() {
        return Err(ReviewError::InvalidPolicy(
            "loop.assisted_output_dir must not be empty".to_owned(),
        ));
    }
    if policy.loop_policy.assisted_slug_prefix.trim().is_empty() {
        return Err(ReviewError::InvalidPolicy(
            "loop.assisted_slug_prefix must not be empty".to_owned(),
        ));
    }
    for source in &policy.candidate_sources {
        if source.trigger_markers.is_empty() {
            return Err(ReviewError::InvalidPolicy(format!(
                "candidate source {} must have trigger markers",
                source.id
            )));
        }
        if rule_by_id(policy, &source.rule_id).is_none() {
            return Err(ReviewError::UnknownRule {
                source_id: source.id.clone(),
                rule_id: source.rule_id.clone(),
            });
        }
    }
    Ok(())
}

fn scan_candidates(
    policy: &AdvisoryPolicy,
    snapshot: &RepositorySnapshot,
) -> Result<Vec<Candidate>, ReviewError> {
    let documents = documents_by_path(snapshot);
    let mut candidates = Vec::with_capacity(policy.candidate_sources.len());

    for source in &policy.candidate_sources {
        let Some(text) = documents.get(source.path.as_str()) else {
            continue;
        };
        if !source
            .trigger_markers
            .iter()
            .all(|marker| text.contains(marker))
        {
            continue;
        }
        let Some(rule) = rule_by_id(policy, &source.rule_id) else {
            return Err(ReviewError::UnknownRule {
                source_id: source.id.clone(),
                rule_id: source.rule_id.clone(),
            });
        };
        let findings = matching_findings(rule, source, text);
        candidates.push(Candidate {
            id: source.id.clone(),
            title: source.title.clone(),
            path: source.path.clone(),
            score: rule.score,
            findings,
            focus: source.focus.clone(),
            packet_focus: rule.packet_focus.clone(),
        });
    }

    candidates.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.id.cmp(&right.id))
    });
    candidates.truncate(policy.max_candidates);
    Ok(candidates)
}

fn matching_findings(rule: &RuleWeight, source: &CandidateSource, text: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    for marker in &source.context_markers {
        if text.contains(marker) {
            findings.push(Finding {
                rule_id: rule.id.clone(),
                score: FINDING_INCREMENT,
                severity: rule.severity.clone(),
                detail: format!("matched context marker `{marker}` in `{}`", source.path),
            });
        }
    }
    if findings.is_empty() {
        findings.push(Finding {
            rule_id: rule.id.clone(),
            score: FINDING_INCREMENT,
            severity: rule.severity.clone(),
            detail: format!("matched trigger markers for `{}`", source.title),
        });
    }
    findings
}

fn documents_by_path(snapshot: &RepositorySnapshot) -> BTreeMap<&str, &str> {
    snapshot
        .documents
        .iter()
        .map(|document| (document.path.as_str(), document.text.as_str()))
        .collect()
}

fn rule_by_id<'a>(policy: &'a AdvisoryPolicy, rule_id: &str) -> Option<&'a RuleWeight> {
    policy.rules.iter().find(|rule| rule.id == rule_id)
}

fn stop_reason(
    snapshot: &RepositorySnapshot,
    mode: &str,
    candidates: &[Candidate],
) -> Option<String> {
    if mode != DRY_RUN_MODE && mode != ASSISTED_MODE {
        return Some(STOP_UNSUPPORTED_MODE.to_owned());
    }
    if !snapshot.dirty_status.trim().is_empty() {
        return Some(STOP_DIRTY_TREE.to_owned());
    }
    if !snapshot.active_cairn_changes.is_empty() {
        return Some(STOP_ACTIVE_CAIRN_CHANGE.to_owned());
    }
    if candidates.is_empty() {
        return Some(STOP_NO_CANDIDATE.to_owned());
    }
    None
}

fn selected_candidate_id(stop_reason: &Option<String>, candidates: &[Candidate]) -> Option<String> {
    if stop_reason.is_some() {
        return None;
    }
    candidates.first().map(|candidate| candidate.id.clone())
}

fn assisted_plan(
    policy: &AdvisoryPolicy,
    mode: &str,
    stop_reason: Option<&str>,
    candidates: &[Candidate],
) -> Option<AssistedPlan> {
    if mode != ASSISTED_MODE || stop_reason.is_some() {
        return None;
    }
    let candidate = candidates.first()?;
    let slug = assisted_slug(&policy.loop_policy.assisted_slug_prefix, &candidate.id);
    let requirement_id = assisted_requirement_id(&candidate.id);
    let spec_path = format!("specs/advisory-review-automation/{ASSISTED_SPEC}");
    Some(AssistedPlan {
        slug: slug.clone(),
        output_dir: format!("{}/{}", policy.loop_policy.assisted_output_dir, slug),
        files: vec![
            AssistedDraftFile {
                relative_path: ASSISTED_PROPOSAL.to_owned(),
                content: render_assisted_proposal(candidate),
            },
            AssistedDraftFile {
                relative_path: ASSISTED_DESIGN.to_owned(),
                content: render_assisted_design(candidate),
            },
            AssistedDraftFile {
                relative_path: ASSISTED_TASKS.to_owned(),
                content: render_assisted_tasks(&requirement_id),
            },
            AssistedDraftFile {
                relative_path: spec_path,
                content: render_assisted_spec(candidate, &requirement_id),
            },
        ],
    })
}

fn receipt_status(stop_reason: Option<&str>) -> &'static str {
    if stop_reason.is_some() {
        STOPPED_STATUS
    } else {
        READY_STATUS
    }
}

fn render_assisted_proposal(candidate: &Candidate) -> String {
    format!(
        "## Why\n\nThe advisory review loop selected `{}` from `{}` as the next bounded review target. The packet asks for concrete validation gaps, negative tests, safety risks, and smaller next checks without treating model output as evidence.\n\n## What Changes\n\n- Inspect the generated advisory packet for `{}`.\n- Apply only source or test changes that preserve Seaglass validation authority.\n- Capture focused evidence before claiming completion.\n\n## Impact\n\n- **Files**: TBD after operator review.\n- **Testing**: smallest relevant Seaglass rail for the accepted change, plus `git diff --check`.\n",
        candidate.title, candidate.path, candidate.id
    )
}

fn render_assisted_design(candidate: &Candidate) -> String {
    format!(
        "## Context\n\nThe advisory loop selected `{}` because `{}`. This draft is operator-reviewed; it is not proof that the target is correct.\n\n## Decisions\n\n### 1. Keep the iteration bounded\n\n**Choice:** Handle one advisory candidate in this package.\n\n**Rationale:** One target keeps source diffs, evidence, and archive review small.\n\n### 2. Preserve validation authority\n\n**Choice:** Treat VibeThinker output as optional critique only.\n\n**Rationale:** Completion claims must come from cargo, nextest, Tiger Style, Cairn, or repo-owned checker evidence.\n\n## Verification Plan\n\nRun the smallest relevant Seaglass validation rail for the accepted edit. Also run the repo-compatible installed `cairn validate --root .`; the repo hygiene checker expects the documented command shape `nix run .#cairn -- validate --root .` to remain visible in design evidence. Finish with `git diff --check`.\n\n## Risks / Trade-offs\n\n- Advisory packets can be stale; re-run the advisory loop if the target changed.\n- Do not weaken assertions, skip rails, or hide failures to improve runtime metrics.\n",
        candidate.title, candidate.focus
    )
}

fn render_assisted_tasks(requirement_id: &str) -> String {
    format!(
        "## Phase 1: Advisory review\n\n- [ ] [serial] Inspect the advisory packet and decide the smallest source/test/doc change to accept. r[{requirement_id}]\n  Trace: `target/advisory-review/packets/`\n  Verification: focused operator notes or saved VibeThinker critique\n- [ ] [serial] Apply the bounded change without weakening assertions or validation rails. r[{requirement_id}]\n  Trace: TBD\n  Verification: focused positive and negative tests where runtime behavior changes\n\n## Phase 2: Validation and archive\n\n- [ ] [serial] Run focused validation, Cairn validation, and `git diff --check`; save evidence. r[{requirement_id}]\n  Trace: `evidence/final/`\n  Verification: `cairn validate --root .`, `git diff --check`\n- [ ] [serial] Sync/archive the completed Cairn after evidence is green. r[{requirement_id}]\n  Trace: `.cairn/archive/`\n  Verification: final archive status and evidence logs\n"
    )
}

fn render_assisted_spec(candidate: &Candidate, requirement_id: &str) -> String {
    format!(
        "# Advisory Review Automation Specification\n\n## Purpose\n\nDraft requirement for one assisted advisory review iteration.\n\n## Requirements\n\n### Requirement: Assisted Review Iteration for {}\n\nThe assisted review iteration for `{}` MUST preserve Seaglass validation authority, MUST include focused positive and negative tests when runtime behavior changes, and MUST archive evidence before claiming completion.\n\nr[{requirement_id}]\n\n#### Scenario: Iteration finishes only after validation\n\n- GIVEN the advisory packet for `{}` has been inspected\n- WHEN the change is prepared for archive\n- THEN focused validation, Cairn validation, and diff hygiene evidence MUST be present and successful\n",
        candidate.title, candidate.id, candidate.id
    )
}

fn assisted_slug(prefix: &str, candidate_id: &str) -> String {
    format!(
        "{}-{}",
        slug_component(prefix),
        slug_component(candidate_id)
    )
}

fn assisted_requirement_id(candidate_id: &str) -> String {
    format!(
        "advisory-review.iteration.{}",
        candidate_id
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() {
                    character
                } else {
                    '.'
                }
            })
            .collect::<String>()
            .trim_matches('.')
    )
}

fn slug_component(input: &str) -> String {
    input
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_owned()
}

fn render_report(
    policy: &AdvisoryPolicy,
    snapshot: &RepositorySnapshot,
    mode: &str,
    candidates: &[Candidate],
    stop_reason: Option<&str>,
) -> String {
    let mut out = String::new();
    out.push_str("# Advisory Review Candidates\n\n");
    out.push_str("Deterministic prefilter for focused VibeThinker review. VibeThinker output is advisory; validation remains cargo, nextest, Tiger Style, Cairn, and repo-owned checker binaries.\n\n");
    out.push_str("## Loop Status\n\n");
    out.push_str(&format!("- mode: `{mode}`\n"));
    out.push_str(&format!("- status: `{}`\n", receipt_status(stop_reason)));
    if let Some(reason) = stop_reason {
        out.push_str(&format!("- stop_reason: `{reason}`\n"));
    }
    out.push_str(&format!(
        "- dirty_status_lines: `{}`\n",
        snapshot.dirty_status.lines().count()
    ));
    out.push_str(&format!(
        "- active_cairn_changes: `{}`\n\n",
        snapshot.active_cairn_changes.len()
    ));

    if candidates.is_empty() {
        out.push_str("## Ranked Candidates\n\nNo configured candidate evidence matched this repository snapshot.\n\n");
    } else {
        out.push_str("## Ranked Candidates\n\n");
        out.push_str("| Rank | Score | Candidate | Path | Top finding |\n");
        out.push_str("| ---: | ---: | --- | --- | --- |\n");
        for (index, candidate) in candidates.iter().enumerate() {
            let rank = index.saturating_add(1);
            let finding = candidate
                .findings
                .first()
                .map(|finding| finding.detail.as_str())
                .unwrap_or("matched configured evidence");
            out.push_str(&format!(
                "| {rank} | {} | `{}` | `{}` | {} |\n",
                candidate.score,
                escape_markdown_table_cell(&candidate.title),
                candidate.path,
                escape_markdown_table_cell(finding)
            ));
        }
        out.push('\n');
    }

    out.push_str("## VibeThinker Prompt Shape\n\n");
    out.push_str(&format!(
        "Use `max_tokens={}`. Packets include a base task, focused findings, an output contract, and an advisory-only warning.\n",
        policy.vibethinker.max_tokens
    ));
    out
}

fn render_packets(policy: &AdvisoryPolicy, candidates: &[Candidate]) -> Vec<PacketArtifact> {
    candidates
        .iter()
        .map(|candidate| PacketArtifact {
            file_name: packet_file_name(&candidate.id),
            content: render_packet(policy, candidate),
        })
        .collect()
}

fn render_packet(policy: &AdvisoryPolicy, candidate: &Candidate) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Advisory Review Packet: `{}`\n\n",
        candidate.title
    ));
    out.push_str(&format!("Candidate: `{}`\n\n", candidate.id));
    out.push_str(&format!("Source path: `{}`\n\n", candidate.path));
    out.push_str("## Ask VibeThinker\n\n");
    out.push_str(&format!(
        "Use `max_tokens={}` and ask:\n\n",
        policy.vibethinker.max_tokens
    ));
    out.push_str("```text\n");
    out.push_str(&policy.vibethinker.base_task);
    out.push_str("\n```\n\n");
    out.push_str("## Output Contract\n\n");
    for item in &policy.vibethinker.output_contract {
        out.push_str(&format!("- {item}\n"));
    }
    out.push_str("\n## Focus\n\n");
    out.push_str(&format!("- {}\n", candidate.focus));
    out.push_str(&format!("- {}\n", candidate.packet_focus));
    out.push_str("\n## Findings\n\n");
    for finding in candidate.findings.iter().take(policy.max_packet_findings) {
        out.push_str(&format!(
            "- **{}** [{} +{}]: {}\n",
            finding.rule_id, finding.severity, finding.score, finding.detail
        ));
    }
    out.push_str("\n## Advisory Boundary\n\n");
    out.push_str("VibeThinker output is advisory-only. Validate accepted advice with the smallest relevant Seaglass rail before claiming completion.\n");
    out
}

fn packet_file_name(candidate_id: &str) -> String {
    let mut file_name = candidate_id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                PACKET_SEPARATOR
            }
        })
        .collect::<String>();
    file_name.push_str(PACKET_EXTENSION);
    file_name
}

fn escape_markdown_table_cell(input: &str) -> String {
    input.replace('|', "\\|").replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLICY_JSON: &str = include_str!("../../../advisory-review/generated/policy.json");
    const REPORT_PATH: &str = "target/advisory-review/candidates.md";
    const PACKET_DIR: &str = "target/advisory-review/packets";

    fn checked_policy() -> AdvisoryPolicy {
        let policy = parse_policy(POLICY_JSON).expect("checked policy must parse");
        validate_policy(&policy).expect("checked policy must be internally consistent");
        policy
    }

    /// The checked policy scans no documents since the root agent notes were removed; these are
    /// the two sources it carried, so candidate behavior stays covered.
    fn policy_with_sources() -> AdvisoryPolicy {
        let mut policy = checked_policy();
        policy.candidate_sources = vec![
            CandidateSource {
                id: "tigerstyle-rollout".to_owned(),
                title: "Tiger Style rollout backlog".to_owned(),
                path: "AGENTS.md".to_owned(),
                rule_id: "tigerstyle-backlog".to_owned(),
                trigger_markers: vec!["Tiger Style".to_owned(), "backlog".to_owned()],
                context_markers: vec![
                    "seaglass-pipeline".to_owned(),
                    "seaglass-web".to_owned(),
                    "functional core".to_owned(),
                ],
                focus: "Identify a narrow cleanup target and the smallest focused replay that avoids known broad-workspace blockers.".to_owned(),
            },
            CandidateSource {
                id: "cairn-evidence-hygiene".to_owned(),
                title: "Cairn evidence and archive hygiene".to_owned(),
                path: "AGENTS.md".to_owned(),
                rule_id: "cairn-hygiene".to_owned(),
                trigger_markers: vec!["Cairn".to_owned(), "archive".to_owned()],
                context_markers: vec![
                    "cairn validate".to_owned(),
                    "evidence".to_owned(),
                    "final status".to_owned(),
                ],
                focus: "Check for stale evidence paths, unresolved failure transcripts, or missing sync/archive validation.".to_owned(),
            },
        ];
        validate_policy(&policy).expect("fixture policy must be internally consistent");
        policy
    }

    fn clean_snapshot() -> RepositorySnapshot {
        RepositorySnapshot {
            dirty_status: String::new(),
            active_cairn_changes: Vec::new(),
            documents: vec![
                DocumentSnapshot {
                    path: "AGENTS.md".to_owned(),
                    text: "Tiger Style backlog seaglass-pipeline seaglass-web functional core\nCairn archive cairn validate evidence final status".to_owned(),
                },
            ],
        }
    }

    // r[verify advisory-review.policy-backed-candidates]
    #[test]
    fn advisory_review_policy_accepts_checked_generated_json() {
        let policy = checked_policy();

        assert_eq!(policy.version, "1");
        assert_eq!(policy.loop_policy.default_mode, DRY_RUN_MODE);
        assert!(!policy.loop_policy.assisted_output_dir.is_empty());
        assert!(!policy.loop_policy.assisted_slug_prefix.is_empty());
        assert!(!policy.vibethinker.output_contract.is_empty());
    }

    // r[verify advisory-review.policy-backed-candidates]
    #[test]
    fn ranks_matching_candidates_and_renders_advisory_packet() {
        let policy = policy_with_sources();
        let snapshot = clean_snapshot();

        let artifacts = build_artifacts(&policy, &snapshot, DRY_RUN_MODE, REPORT_PATH, PACKET_DIR)
            .expect("clean snapshot should build artifacts");

        assert_eq!(artifacts.receipt.status, READY_STATUS);
        assert_eq!(artifacts.receipt.stop_reason, None);
        assert_eq!(
            artifacts.receipt.selected_candidate,
            Some("tigerstyle-rollout".to_owned())
        );
        assert_eq!(artifacts.assisted_plan, None);
        assert!(artifacts.receipt.assisted_files.is_empty());
        assert!(artifacts.report.contains("Advisory Review Candidates"));
        assert!(artifacts.report.contains("VibeThinker output is advisory"));
        assert!(artifacts
            .packets
            .iter()
            .any(|packet| packet.content.contains("Advisory Boundary")));
    }

    // r[verify advisory-review.bounded-dry-run-loop]
    #[test]
    fn dirty_tree_stops_without_selecting_candidate() {
        let policy = policy_with_sources();
        let mut snapshot = clean_snapshot();
        snapshot.dirty_status = "?? docs/untracked.md".to_owned();

        let artifacts = build_artifacts(&policy, &snapshot, DRY_RUN_MODE, REPORT_PATH, PACKET_DIR)
            .expect("dirty snapshot should still render a receipt");

        assert_eq!(artifacts.receipt.status, STOPPED_STATUS);
        assert_eq!(
            artifacts.receipt.stop_reason,
            Some(STOP_DIRTY_TREE.to_owned())
        );
        assert_eq!(artifacts.receipt.selected_candidate, None);
        assert!(!artifacts.packets.is_empty());
    }

    // r[verify advisory-review.assisted-draft-mode]
    #[test]
    fn assisted_mode_renders_lifecycle_draft_files() {
        let policy = policy_with_sources();
        let snapshot = clean_snapshot();

        let artifacts = build_artifacts(&policy, &snapshot, ASSISTED_MODE, REPORT_PATH, PACKET_DIR)
            .expect("assisted snapshot should build artifacts");
        let plan = artifacts
            .assisted_plan
            .as_ref()
            .expect("assisted mode should produce a draft plan");

        assert_eq!(artifacts.receipt.status, READY_STATUS);
        assert_eq!(artifacts.receipt.stop_reason, None);
        assert_eq!(
            artifacts.receipt.assisted_change_slug,
            Some("advisory-review-tigerstyle-rollout".to_owned())
        );
        assert_eq!(plan.files.len(), 4);
        assert!(plan
            .files
            .iter()
            .any(|file| file.relative_path == ASSISTED_PROPOSAL));
        assert!(plan.files.iter().any(|file| {
            file.relative_path
                .contains("specs/advisory-review-automation/spec.md")
        }));
        assert!(artifacts
            .receipt
            .assisted_files
            .iter()
            .any(|path| path.ends_with("proposal.md")));
    }

    // r[verify advisory-review.assisted-draft-mode]
    #[test]
    fn assisted_mode_dirty_tree_stops_without_draft_files() {
        let policy = policy_with_sources();
        let mut snapshot = clean_snapshot();
        snapshot.dirty_status = "?? docs/untracked.md".to_owned();

        let artifacts = build_artifacts(&policy, &snapshot, ASSISTED_MODE, REPORT_PATH, PACKET_DIR)
            .expect("dirty assisted snapshot should still render a receipt");

        assert_eq!(artifacts.receipt.status, STOPPED_STATUS);
        assert_eq!(
            artifacts.receipt.stop_reason,
            Some(STOP_DIRTY_TREE.to_owned())
        );
        assert_eq!(artifacts.assisted_plan, None);
        assert!(artifacts.receipt.assisted_files.is_empty());
    }

    // r[verify advisory-review.bounded-dry-run-loop]
    #[test]
    fn unsupported_mode_stops_before_candidate_selection() {
        let policy = policy_with_sources();
        let snapshot = clean_snapshot();

        let artifacts = build_artifacts(&policy, &snapshot, "apply", REPORT_PATH, PACKET_DIR)
            .expect("unsupported mode should render a receipt");

        assert_eq!(
            artifacts.receipt.stop_reason,
            Some(STOP_UNSUPPORTED_MODE.to_owned())
        );
        assert_eq!(artifacts.receipt.selected_candidate, None);
    }

    // r[verify advisory-review.policy-backed-candidates]
    #[test]
    fn no_matching_documents_do_not_fabricate_candidates() {
        let policy = policy_with_sources();
        let snapshot = RepositorySnapshot {
            dirty_status: String::new(),
            active_cairn_changes: Vec::new(),
            documents: vec![DocumentSnapshot {
                path: "AGENTS.md".to_owned(),
                text: "unrelated notes".to_owned(),
            }],
        };

        let artifacts = build_artifacts(&policy, &snapshot, DRY_RUN_MODE, REPORT_PATH, PACKET_DIR)
            .expect("missing evidence should still render a receipt");

        assert!(artifacts.candidates.is_empty());
        assert!(artifacts.packets.is_empty());
        assert_eq!(
            artifacts.receipt.stop_reason,
            Some(STOP_NO_CANDIDATE.to_owned())
        );
        assert!(artifacts
            .report
            .contains("No configured candidate evidence"));
    }

    // r[verify advisory-review.policy-backed-candidates]
    #[test]
    fn invalid_policy_rejects_unknown_rule_reference() {
        let mut policy = policy_with_sources();
        policy.candidate_sources[0].rule_id = "missing-rule".to_owned();

        let error = build_artifacts(
            &policy,
            &clean_snapshot(),
            DRY_RUN_MODE,
            REPORT_PATH,
            PACKET_DIR,
        )
        .expect_err("unknown rule must fail closed");

        assert_eq!(
            error,
            ReviewError::UnknownRule {
                source_id: "tigerstyle-rollout".to_owned(),
                rule_id: "missing-rule".to_owned(),
            }
        );
    }
}
