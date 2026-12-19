const PROFILE_MANIFEST: &str = "docs/dogfood-readiness-profiles.json";
const CHECKLIST_JSON: &str = "docs/dogfood-p2p-networking-readiness.json";
const CHECKLIST_DOC: &str = "docs/dogfood-p2p-networking-readiness.md";
const RELEASE_READINESS_DOC: &str = "docs/dogfood-release-readiness.md";
const SUPPORTED_SURFACE_DOC: &str = "docs/dogfood-supported-surface.md";
const RELEASE_RAIL_LAUNCHER: &str = "scripts/dogfood-release-readiness.sh";
const RELEASE_RAIL_SOURCE_DIR: &str = "seaglass-script-tools/src/dogfood/release/readiness";
const HARNESS_GATE: &str = "scripts/check-dogfood-p2p-networking-harness.sh";
const CAPTURE_GATE: &str = "scripts/capture-dogfood-p2p-networking.sh";
const TARGET_BOUNDARY: &str = "local-iroh-two-peer-agent-rpc-no-relay";
const SUCCESS_MESSAGE: &str = "dogfood p2p-networking boundary ok: supported-bounded checklist";

const REQUIRED_BLOCKERS: &[&str] = &[
    "default-local",
    "native-rpc",
    "vm-app-matrix",
    "browser-matrix",
    "optional-expensive",
    "public-production",
];

const REQUIRED_EVIDENCE_FAMILY_IDS: &[&str] = &[
    "two-peer-positive-path",
    "malformed-unauthorized-rejection",
    "stale-missing-evidence-rejection",
    "disconnect-timeout-cleanup",
    "support-boundary-summary",
];

const REQUIRED_DOC_REFERENCES: &[&str] = &[
    "dogfood-p2p-networking-readiness.md",
    "dogfood-p2p-networking-readiness.json",
    HARNESS_GATE,
    CAPTURE_GATE,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub evidence_family_count: usize,
    pub blocker_count: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("failed to parse {path}: {source}")]
    ParseJson {
        path: &'static str,
        source: serde_json::Error,
    },
    #[error("missing p2p-networking profile")]
    MissingProfile,
    #[error("p2p-networking profile must be supported only after bounded evidence gate is wired")]
    ProfileStatus,
    #[error("p2p-networking must not be required by default")]
    ProfileRequiredByDefault,
    #[error("p2p-networking must expose the bounded harness gate")]
    ProfileGate,
    #[error("p2p-networking must expose the bounded capture gate")]
    ProfileCaptureGate,
    #[error("missing P2P readiness JSON checklist")]
    MissingChecklistJson,
    #[error("missing P2P readiness Markdown checklist")]
    MissingChecklistDoc,
    #[error("P2P checklist profile mismatch")]
    ChecklistProfile,
    #[error("P2P checklist must state supported-bounded")]
    ChecklistStatus,
    #[error("P2P checklist must name the bounded supported target")]
    ChecklistTarget,
    #[error("P2P checklist must not be required by default")]
    ChecklistRequiredByDefault,
    #[error("P2P checklist evidence status must be ready after promotion")]
    ChecklistEvidenceStatus,
    #[error("P2P checklist must name every adjacent profile that cannot satisfy P2P: {actual:?}")]
    ChecklistBlockers { actual: Vec<String> },
    #[error("P2P checklist required_evidence_families must be a list")]
    EvidenceFamiliesType,
    #[error("P2P checklist evidence family mismatch: {actual:?}")]
    EvidenceFamilyIds { actual: Vec<String> },
    #[error("P2P evidence family must be ready after promotion: {id}")]
    EvidenceFamilyStatus { id: String },
    #[error("P2P evidence family missing description: {id}")]
    EvidenceFamilyDescription { id: String },
    #[error("{name} must state P2P boundary")]
    MissingP2pText { name: &'static str },
    #[error("{name} must name the bounded P2P target")]
    MissingTarget { name: &'static str },
    #[error("P2P boundary docs missing required reference: {reference}")]
    MissingRequiredReference { reference: &'static str },
    #[error("support matrix must keep native RPC row separate from P2P")]
    MissingNativeRpcSeparation,
    #[error("support matrix must keep broad P2P row")]
    MissingBroadP2pRow,
    #[error("P2P profile description must not imply broad support")]
    ProfileBroadSupportBoundary,
    #[error("release rail must expose generic readiness profile delegation after shell migration")]
    ReleaseRailProfileDelegation,
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!REQUIRED_DOC_REFERENCES.is_empty());

    let manifest = io::json(repo_root, PROFILE_MANIFEST)?;
    let Some(p2p) = manifest
        .get("profiles")
        .and_then(|profiles| profiles.get("p2p-networking"))
    else {
        return Err(Error::MissingProfile);
    };
    profile::validate(p2p)?;

    if !repo_root.join(CHECKLIST_JSON).is_file() {
        return Err(Error::MissingChecklistJson);
    }
    if !repo_root.join(CHECKLIST_DOC).is_file() {
        return Err(Error::MissingChecklistDoc);
    }

    let checklist = io::json(repo_root, CHECKLIST_JSON)?;
    let boundary_readiness_summary = checklist::validate(&checklist)?;

    let readiness_text = io::text(repo_root, RELEASE_READINESS_DOC)?;
    let surface_doc_text = io::text(repo_root, SUPPORTED_SURFACE_DOC)?;
    let release_launcher = io::text(repo_root, RELEASE_RAIL_LAUNCHER)?;
    let release_source = io::rust_tree(repo_root, RELEASE_RAIL_SOURCE_DIR)?;
    let release_contract = format!("{release_launcher}\n{release_source}");
    let checklist_doc = io::text(repo_root, CHECKLIST_DOC)?;

    for (text, name) in [
        (readiness_text.as_str(), "release readiness docs"),
        (surface_doc_text.as_str(), "support matrix"),
        (checklist_doc.as_str(), "P2P checklist docs"),
    ] {
        docs::text(docs::DocText { text, name })?;
    }

    docs::release_rail_profile_delegation(&release_contract)?;

    let readiness_surface_doc_text = format!("{readiness_text}\n{surface_doc_text}");
    for reference in REQUIRED_DOC_REFERENCES {
        if !readiness_surface_doc_text.contains(reference) {
            return Err(Error::MissingRequiredReference { reference });
        }
    }
    if !surface_doc_text
        .contains("Native daemon, MCP/native bridge, and agent-session RPC local lifecycle")
    {
        return Err(Error::MissingNativeRpcSeparation);
    }
    if !surface_doc_text.contains("Broad P2P/relay networking deployment surfaces") {
        return Err(Error::MissingBroadP2pRow);
    }

    Ok(boundary_readiness_summary)
}

pub fn success_message() -> &'static str {
    SUCCESS_MESSAGE
}

#[path = "boundary/checklist.rs"]
mod checklist;
#[path = "boundary/docs.rs"]
mod docs;
#[path = "boundary/io.rs"]
mod io;
#[path = "boundary/profile.rs"]
mod profile;

#[cfg(test)]
#[path = "boundary/tests.rs"]
mod tests;
