const CANONICAL_SOURCE_PATH: &str = "docs/public-production-readiness-plan.ncl";
const MARKDOWN_VIEW_PATH: &str = "docs/public-production-readiness-plan.md";
const JSON_VIEW_PATH: &str = "docs/dogfood-public-production-readiness.json";
const UNSUPPORTED_FAIL_CLOSED: &str = "unsupported-fail-closed";
const PUBLIC_PRODUCTION_PROFILE: &str = "public-production";
const NULL_GATE_MARKER: &str = "gate=null";
#[cfg(test)]
const SUPPORT_POLICY_FAMILY_ID: &str = "sla-support-policy";
const READY_STATUS: &str = "ready";
const NOT_READY_STATUS: &str = "not-ready";
const REQUIRED_EVIDENCE_STATUS: &str = "not-ready";
const RECEIPT_REQUIREMENTS: &[&str] = &[
    "revision",
    "environment",
    "owner",
    "artifact_paths",
    "rollback_context",
];
const REQUIRED_ARTIFACT_FIELDS: &[&str] = &[
    "family_id",
    "status",
    "revision",
    "environment",
    "owner",
    "artifact_paths",
    "rollback_context",
    "captured_at",
];
const REQUIRED_NON_SUBSTITUTION_INPUTS: &[&str] = &[
    "dogfood",
    "default-local",
    "optional-expensive",
    "connector-production",
    "staging",
    "synthetic",
    "local/container",
    "support-bundle",
    "assembler-only",
];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Checked(#[from] crate::checked_view::Error),
    #[error(transparent)]
    BoundaryContract(#[from] crate::readiness_boundary_contracts::Error),
    #[error("failed to render readiness JSON: {message}")]
    RenderJson { message: String },
    #[error("public-production readiness canonical source mismatch: {field}")]
    CanonicalField { field: &'static str },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Plan {
    profile: String,
    profile_guard: ProfileGuard,
    target_revision_rule: String,
    redaction_policy: RedactionPolicy,
    evidence_families: Vec<EvidenceFamily>,
    non_substitution_inputs: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct ProfileGuard {
    public_production_status: String,
    required_by_default: bool,
    gate: String,
    marker: String,
    promotion_change_required: bool,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct RedactionPolicy {
    repo_owned_evidence: String,
    forbidden_repo_material: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct EvidenceFamily {
    id: String,
    current_status: String,
    owner_intake: String,
    artifact_paths: Vec<String>,
    checker_status: String,
    blocker_status: String,
    target_revision_freshness: String,
    closeout_verification: String,
    non_substitution: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
struct ChecklistView {
    profile: String,
    status: String,
    scope: String,
    non_promoting: bool,
    required_evidence_status: String,
    receipt_requirements: Vec<String>,
    evidence_families: Vec<ChecklistFamily>,
    required_artifact_fields: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
struct ChecklistFamily {
    id: String,
    status: String,
    description: String,
    required_artifact_fields: Vec<String>,
    owner: String,
    environment: String,
    artifact_paths: Vec<String>,
    rollback_context: String,
    freshness_policy: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub evidence_family_count: usize,
    pub non_substitution_input_count: usize,
}

pub fn success_message() -> &'static str {
    "public-production readiness views match canonical source"
}

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    let plan = io::export_plan(repo_root)?;
    io::validate_contract(repo_root, &plan)?;
    let Expected {
        markdown,
        json,
        report,
    } = render_expected(&plan)?;
    crate::checked_view::check_rendered_views(
        repo_root,
        &[
            crate::checked_view::Document::new(MARKDOWN_VIEW_PATH, markdown),
            crate::checked_view::Document::new(JSON_VIEW_PATH, json),
        ],
    )?;
    Ok(report)
}

pub fn write(repo_root: &std::path::Path) -> Result<Report> {
    let plan = io::export_plan(repo_root)?;
    io::validate_contract(repo_root, &plan)?;
    let Expected {
        markdown,
        json,
        report,
    } = render_expected(&plan)?;
    crate::checked_view::write_rendered_views(
        repo_root,
        &[
            crate::checked_view::Document::new(MARKDOWN_VIEW_PATH, markdown),
            crate::checked_view::Document::new(JSON_VIEW_PATH, json),
        ],
    )?;
    Ok(report)
}

struct Expected {
    markdown: String,
    json: String,
    report: Report,
}

fn render_expected(plan: &Plan) -> Result<Expected> {
    rules::canonical(plan)?;
    Ok(Expected {
        markdown: render::markdown(plan)?,
        json: render::json(plan)?,
        report: Report {
            evidence_family_count: plan.evidence_families.len(),
            non_substitution_input_count: plan.non_substitution_inputs.len(),
        },
    })
}

#[path = "views/io.rs"]
mod io;
#[path = "views/render.rs"]
mod render;
#[path = "views/rules.rs"]
mod rules;

#[cfg(test)]
#[path = "views/tests.rs"]
mod tests;
