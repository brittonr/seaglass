const MANIFEST_PATH: &str = "docs/dogfood-readiness-profiles.json";
const SUPPORT_PATH: &str = "docs/dogfood-supported-surface.md";
const TYPED_PROFILE_PATH: &str = "docs/readiness-profiles.ncl";

const REQUIRED_PROFILES: &[&str] = &[
    "default-local",
    "optional-expensive",
    "browser-matrix",
    "browser-visual-editor",
    "vm-app-matrix",
    "file-format-matrix",
    "cache-regression",
    "native-cli-subcommands",
    "native-rpc",
    "p2p-networking",
    "public-production",
];

const REQUIRED_RULES: &[&str] = &[
    "supported_requires_executable_gate_or_archived_evidence",
    "unsupported_profiles_must_fail_closed",
    "blocked_profiles_must_not_pass_as_promotion_evidence",
    "public_production_must_not_be_inferred_from_dogfood",
];
const REQUIRED_TYPED_PROFILES: &[&str] = &[
    "local",
    "ci",
    "browser-e2e",
    "visual-regression",
    "live-external",
    "offline",
    "release",
];
const REQUIRED_LIVE_CONNECTORS: &[&str] =
    &["postgres", "postgres-rust-adapter", "s3", "http-webhook"];
const LIVE_SUBSTITUTION_TOKENS: &[&str] = &["dogfood", "staging", "synthetic"];
const LOCAL_TYPED_PROFILE: &str = "local";
const LIVE_EXTERNAL_TYPED_PROFILE: &str = "live-external";
const RELEASE_TYPED_PROFILE: &str = "release";

const OPTIONAL_PROFILE_CLASSIFICATIONS: &[&str] = &["scheduled", "promotion-gated", "manual"];
const OPTIONAL_EVIDENCE_FRESHNESS: &str = "P30D";
const MISSING_GATE_SENTINEL: &str = "<missing>";
const COMMAND_OUTPUT_LIMIT_BYTES: u64 = 64 * 1024;

const SUPPORT_PHRASES: &[&str] = &[
    "Booted VM/app matrix",
    "Browser visual editor beyond the shared dogfood fixture",
    "Additional file formats beyond the receipt fixture CSV path",
    "Cache acceleration and skip-unchanged optimization",
    "Native CLI subcommands other than the `seaglass-run` dogfood path",
    "Native daemon, MCP/native bridge, and agent-session RPC local lifecycle",
    "Broad P2P/relay networking deployment surfaces",
    "Public production deployment/SLA/customer release",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Listed(Vec<String>),
    Supported { name: String, status: String },
    BlockedUntilEvidence { name: String },
    UnsupportedFailClosed { name: String },
}

#[derive(Debug, serde::Deserialize)]
struct Manifest {
    profiles: std::collections::BTreeMap<String, Entry>,
    support_claim_rules: std::collections::BTreeMap<String, bool>,
}

#[derive(Debug, serde::Deserialize)]
struct Entry {
    status: String,
    required_by_default: bool,
    surfaces: Vec<String>,
    gate: Option<String>,
    blocker_gate: Option<String>,
    classification: Option<String>,
    owner: Option<String>,
    rationale: Option<String>,
    evidence_freshness: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct TypedProfileSet {
    profiles: Vec<TypedProfile>,
}

#[derive(Debug, serde::Deserialize)]
struct TypedProfile {
    name: String,
    purpose: String,
    environment: String,
    default_local: bool,
    required_rails: Vec<String>,
    optional_rails: Vec<String>,
    gate_classes: Vec<String>,
    evidence_roots: Vec<String>,
    exclusions: Vec<String>,
    failure_handoff: String,
    live_connector_scope: Vec<String>,
    release_handoff: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("usage: scripts/check-dogfood-readiness-profile.sh [--profile NAME] [--list]")]
    Usage,
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("failed to parse {path}: {source}")]
    ParseManifest {
        path: &'static str,
        source: serde_json::Error,
    },
    #[error("failed to evaluate {path}: {source}")]
    EvaluateTypedProfiles {
        path: &'static str,
        source: seaglass_nickel_eval::NickelError,
    },
    #[error("readiness profile manifest missing profiles: {missing:?}")]
    MissingProfiles { missing: Vec<String> },
    #[error("typed readiness profile data missing profiles: {missing:?}")]
    MissingTypedProfiles { missing: Vec<String> },
    #[error("typed readiness profile {name} field {field} must be non-empty")]
    InvalidTypedProfileField { name: String, field: &'static str },
    #[error("only typed readiness profile local may be default-local: {name}")]
    InvalidTypedDefaultLocal { name: String },
    #[error("typed readiness profile local must set default_local=true")]
    MissingTypedDefaultLocal,
    #[error("typed readiness profile live-external must list connector {connector}")]
    MissingTypedLiveConnector { connector: &'static str },
    #[error("typed readiness profile {name} live_connector_scope belongs only on live-external")]
    InvalidTypedLiveScope { name: String },
    #[error("typed readiness profile release must set release_handoff=true")]
    MissingTypedReleaseHandoff,
    #[error("typed readiness profile {name} must not set release_handoff outside release")]
    InvalidTypedReleaseHandoff { name: String },
    #[error("typed readiness profile live-external must not substitute {token} evidence")]
    InvalidTypedLiveSubstitution { token: &'static str },
    #[error("support claim rule must be true: {key}")]
    MissingSupportRule { key: &'static str },
    #[error("profile {name} has invalid status {status:?}")]
    InvalidStatus { name: String, status: String },
    #[error("profile {name} must list non-empty surface identifiers")]
    InvalidSurfaces { name: String },
    #[error("only default-local can be required by default: {name}")]
    InvalidRequiredByDefault { name: String },
    #[error("supported profile {name} must cite an executable gate")]
    SupportedMissingGate { name: String },
    #[error("supported profile {name} must not cite a blocker gate")]
    SupportedHasBlocker { name: String },
    #[error(
        "optional supported profile {name} must declare scheduled, promotion-gated, or manual classification"
    )]
    OptionalMissingClassification { name: String },
    #[error("optional supported profile {name} has invalid classification {classification:?}")]
    OptionalInvalidClassification {
        name: String,
        classification: String,
    },
    #[error("optional supported profile {name} must declare non-empty owner")]
    OptionalMissingOwner { name: String },
    #[error("optional supported profile {name} must declare non-empty rationale")]
    OptionalMissingRationale { name: String },
    #[error("optional supported profile {name} must declare evidence freshness {expected}")]
    OptionalMissingFreshness {
        name: String,
        expected: &'static str,
    },
    #[error("supported profile {name} gate missing: {gate}")]
    SupportedGateMissing { name: String, gate: String },
    #[error("supported profile {name} gate is not executable: {gate}")]
    SupportedGateNotExecutable { name: String, gate: String },
    #[error("non-supported profile {name} must not cite passable gate evidence yet")]
    NonSupportedHasGate { name: String },
    #[error("profile {name} blocker gate missing: {gate}")]
    BlockerGateMissing { name: String, gate: String },
    #[error("profile {name} blocker gate is not executable: {gate}")]
    BlockerGateNotExecutable { name: String, gate: String },
    #[error("support matrix missing promotion surface phrase: {phrase}")]
    SupportMissingPhrase { phrase: &'static str },
    #[error("support matrix must link readiness profile manifest")]
    SupportMissingManifestLink,
    #[error("support matrix must state public-production fail-closed rule")]
    SupportMissingPublicProductionRule,
    #[error("support matrix must state bounded p2p-networking support rule")]
    SupportMissingP2pRule,
    #[error("unknown readiness profile: {name}")]
    UnknownProfile { name: String },
    #[error(
        "vm-app-matrix profile requires SEAGLASS_VM_APP_EVIDENCE_DIR pointing at captured VM boot and HTTP app evidence"
    )]
    MissingVmEvidenceDir,
    #[error(
        "browser-matrix profile requires SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR pointing at captured per-target browser evidence"
    )]
    MissingBrowserEvidenceDir,
    #[error(
        "p2p-networking profile requires SEAGLASS_P2P_NETWORKING_EVIDENCE_DIR pointing at captured two-peer P2P evidence"
    )]
    MissingP2pEvidenceDir,
    #[error("profile gate failed: {source}")]
    GateFailed { source: crate::command::Error },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn run(repo_root: &std::path::Path, args: &[String]) -> Result<Outcome> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(repo_root.components().next().is_some());

    let options = parse_args(args)?;
    let manifest = read_manifest(repo_root)?;
    let typed_profiles = read_typed_profiles(repo_root)?;
    rules::manifest(repo_root, &manifest)?;
    rules::support_doc(repo_root)?;
    rules::typed_profiles(&typed_profiles)?;

    if options.should_list_profiles {
        return Ok(Outcome::Listed(rules::format_list(&manifest)));
    }

    let profile = manifest
        .profiles
        .get(&options.profile)
        .ok_or_else(|| Error::UnknownProfile {
            name: options.profile.clone(),
        })?;

    match profile.status.as_str() {
        "supported" => {
            if options.profile != "default-local" {
                gates::run_supported(repo_root, &options.profile, profile)?;
            }
            Ok(Outcome::Supported {
                name: options.profile,
                status: profile.status.clone(),
            })
        }
        "blocked-until-evidence" => Ok(Outcome::BlockedUntilEvidence {
            name: options.profile,
        }),
        "unsupported-fail-closed" => Ok(Outcome::UnsupportedFailClosed {
            name: options.profile,
        }),
        _ => Err(Error::InvalidStatus {
            name: options.profile,
            status: profile.status.clone(),
        }),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Options {
    profile: String,
    should_list_profiles: bool,
}

fn parse_args(args: &[String]) -> Result<Options> {
    let mut profile = "default-local".to_string();
    let mut should_list_profiles = false;
    let mut should_skip_value = false;
    debug_assert_eq!(profile, "default-local");
    debug_assert!(!should_skip_value);

    for (index, arg) in args.iter().enumerate() {
        if should_skip_value {
            should_skip_value = false;
            continue;
        }
        match arg.as_str() {
            "--profile" => {
                let value_index = index.checked_add(1).ok_or(Error::Usage)?;
                profile = args.get(value_index).ok_or(Error::Usage)?.to_string();
                should_skip_value = true;
            }
            "--list" => should_list_profiles = true,
            _ => return Err(Error::Usage),
        }
    }
    Ok(Options {
        profile,
        should_list_profiles,
    })
}

fn read_manifest(repo_root: &std::path::Path) -> Result<Manifest> {
    let text = std::fs::read_to_string(repo_root.join(MANIFEST_PATH)).map_err(|source| {
        Error::ReadFile {
            path: MANIFEST_PATH,
            source,
        }
    })?;
    serde_json::from_str(&text).map_err(|source| Error::ParseManifest {
        path: MANIFEST_PATH,
        source,
    })
}

fn read_typed_profiles(repo_root: &std::path::Path) -> Result<TypedProfileSet> {
    seaglass_nickel_eval::evaluate_file(&repo_root.join(TYPED_PROFILE_PATH)).map_err(|source| {
        Error::EvaluateTypedProfiles {
            path: TYPED_PROFILE_PATH,
            source,
        }
    })
}

#[path = "profile/gates.rs"]
mod gates;
#[path = "profile/rules.rs"]
mod rules;

#[cfg(test)]
#[path = "profile/tests.rs"]
mod tests;
