const SOURCE_PATH: &str = "docs/release-readiness-boundary-docs.ncl";
const RELEASE_SCOPE_DOC_PATH: &str = "docs/release-connector-support-scope.md";
const CONNECTOR_MATRIX_DOC_PATH: &str = "docs/connector-readiness-matrix.md";
const PUBLIC_PRODUCTION_PLAN_DOC_PATH: &str = "docs/public-production-readiness-plan.md";
const UNSUPPORTED_FAIL_CLOSED: &str = "unsupported-fail-closed";
const GATE_NULL_MARKER: &str = "gate=null";
const REQUIRED_BY_DEFAULT_FALSE_MARKER: &str = "required_by_default=false";
const BOUNDED_SUPPORT_STATUS: &str = "bounded connector support only";
const PUBLIC_PRODUCTION_READY_FALSE_MARKER: &str = "state_boundaries.public_production_ready=false";
const PROMOTION_ELIGIBLE_MARKER: &str = "eligible_for_promotion=true";
const PRODUCTION_SUPPORTED_MARKER: &str = "production_supported=true";
const REQUIRED_CONNECTOR_IDS: &[&str] = &["s3-object-store", "http-webhook", "postgres-database"];
const REQUIRED_NON_SUBSTITUTION_INPUTS: &[&str] = &[
    "Dogfood readiness",
    "optional-expensive gates",
    "connector support bundles",
    "default-off live-smoke receipts",
    "connector production-promotion receipts",
    "assembler outputs",
];
const FORBIDDEN_RAW_MARKERS: &[&str] = &[
    "authorization:",
    "api_key=",
    "access_token=",
    "refresh_token=",
    "token=",
    "password=",
    "secret=",
    "set-cookie:",
    "cookie:",
    "bearer ",
    "connection_string=",
    "customer_id=",
    "://",
];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Checked(#[from] crate::checked_view::Error),
    #[error(transparent)]
    BoundaryContract(#[from] crate::readiness_boundary_contracts::Error),
    #[error("release/readiness boundary source mismatch: {field}")]
    SourceField { field: &'static str },
    #[error("release/readiness boundary docs missing marker in {path}: {marker}")]
    MissingMarker {
        path: &'static str,
        marker: &'static str,
    },
    #[error("release/readiness boundary docs contain forbidden marker in {path}: {marker}")]
    ForbiddenMarker {
        path: &'static str,
        marker: &'static str,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Source {
    intro: String,
    support_status: String,
    connector_state_boundary: ConnectorState,
    connectors: Vec<ConnectorSupportSlice>,
    public_production_boundary: PublicProduction,
    operator_summary_handoff: String,
    redaction_policy: crate::readiness_boundary_contracts::SharedRedactionPolicy,
    verification_rails: Vec<String>,
    redaction_boundary: String,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct ConnectorState {
    eligibility_state: String,
    support_state: String,
    public_production_state: String,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct ConnectorSupportSlice {
    id: String,
    name: String,
    supported_slice: String,
    evidence_boundary: String,
    default_live_access: String,
    unsupported_label: String,
    unsupported_adjacent_capabilities: String,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct PublicProduction {
    status: String,
    required_by_default: bool,
    gate: String,
    required_completion_rule: String,
    evidence_replacements: Vec<String>,
    non_substitution_inputs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub connector_count: usize,
    pub verification_rail_count: usize,
}

struct ExpectedView {
    release_scope_doc: String,
    report: Report,
}

pub fn success_message() -> &'static str {
    "release/readiness boundary docs match structured source"
}

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    let source = io::export_source(repo_root)?;
    io::validate_contract(repo_root, &source)?;
    let ExpectedView {
        release_scope_doc,
        report,
    } = render_expected(&source)?;
    crate::checked_view::check_rendered_views(
        repo_root,
        &[crate::checked_view::Document::new(
            RELEASE_SCOPE_DOC_PATH,
            release_scope_doc,
        )],
    )?;
    io::existing_view_markers(repo_root, &source)?;
    Ok(report)
}

pub fn write(repo_root: &std::path::Path) -> Result<Report> {
    let source = io::export_source(repo_root)?;
    io::validate_contract(repo_root, &source)?;
    let ExpectedView {
        release_scope_doc,
        report,
    } = render_expected(&source)?;
    crate::checked_view::write_rendered_views(
        repo_root,
        &[crate::checked_view::Document::new(
            RELEASE_SCOPE_DOC_PATH,
            release_scope_doc,
        )],
    )?;
    io::existing_view_markers(repo_root, &source)?;
    Ok(report)
}

fn render_expected(source: &Source) -> Result<ExpectedView> {
    Ok(ExpectedView {
        release_scope_doc: render::scope(source)?,
        report: Report {
            connector_count: source.connectors.len(),
            verification_rail_count: source.verification_rails.len(),
        },
    })
}

#[path = "docs/io.rs"]
mod io;
#[path = "docs/render.rs"]
mod render;
#[path = "docs/rules.rs"]
mod rules;

#[cfg(test)]
#[path = "docs/tests.rs"]
mod tests;
