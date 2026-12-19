#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
anyhow = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
---

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;

const OK: u8 = 0;
const FAIL: u8 = 1;
const PROFILE_MANIFEST: &str = "docs/dogfood-readiness-profiles.json";
const SUPPORT_MATRIX: &str = "docs/dogfood-supported-surface.md";
const FINAL_EVIDENCE_DIR: &str = "evidence/final";
const CURRENT_EVIDENCE_NOT_BEFORE: &str = "2026-05-09";

#[derive(Clone, Copy)]
enum EvidenceFreshness {
    CurrentSupportedProfile { not_before: &'static str },
    ArchivedDurableBoundary,
}

#[derive(Debug, Deserialize)]
struct ReadinessManifest {
    profiles: BTreeMap<String, Profile>,
    support_claim_rules: BTreeMap<String, bool>,
}

#[derive(Debug, Deserialize)]
struct Profile {
    status: String,
    required_by_default: bool,
    surfaces: Vec<String>,
    gate: Option<String>,
    blocker_gate: Option<String>,
}

struct EvidenceExpectation {
    profile: &'static str,
    path: &'static str,
    markers: &'static [&'static str],
    freshness: EvidenceFreshness,
}

const fn current_evidence(
    profile: &'static str,
    path: &'static str,
    markers: &'static [&'static str],
    not_before: &'static str,
) -> EvidenceExpectation {
    EvidenceExpectation {
        profile,
        path,
        markers,
        freshness: EvidenceFreshness::CurrentSupportedProfile { not_before },
    }
}

const fn archived_evidence(
    profile: &'static str,
    path: &'static str,
    markers: &'static [&'static str],
) -> EvidenceExpectation {
    EvidenceExpectation {
        profile,
        path,
        markers,
        freshness: EvidenceFreshness::ArchivedDurableBoundary,
    }
}

const EVIDENCE: &[EvidenceExpectation] = &[
    current_evidence(
        "default-local",
        "evidence/final/2026-06-29-current-head-default-local-readiness-receipt.txt",
        &[
            "dogfood release-readiness rail passed",
            "status: pass",
            "EXIT: 0",
        ],
        CURRENT_EVIDENCE_NOT_BEFORE,
    ),
    current_evidence(
        "browser-matrix",
        "evidence/final/2026-10-02-browser-matrix-omp-current-summary.txt",
        &[
            "dogfood browser matrix passed: 1 configured target(s): desktop-omp-1280x800",
            "dogfood browser matrix fail-closed ok",
            "dogfood browser matrix unsupported-target fail-closed ok",
            "readiness promotion profile ok: browser-matrix (supported)",
            "EXIT: 0",
        ],
        "2026-10-02",
    ),
    current_evidence(
        "browser-visual-editor",
        "evidence/final/2026-10-02-browser-visual-editor-omp-current-summary.txt",
        &[
            "dogfood browser visual-editor passed: interaction_pipeline visual_regression",
            "readiness promotion profile ok: browser-visual-editor (supported)",
            "EXIT: 0",
        ],
        "2026-10-02",
    ),
    current_evidence(
        "vm-app-matrix",
        "evidence/final/2026-10-02-vm-app-matrix-current-summary.txt",
        &[
            "dogfood vm/app matrix passed: 1 target(s)",
            "dogfood vm/app matrix fail-closed ok",
            "vm-app-smoke",
            "readiness promotion profile ok: vm-app-matrix (supported)",
            "EXIT: 0",
        ],
        "2026-10-02",
    ),
    current_evidence(
        "file-format-matrix",
        "evidence/final/2026-05-22-file-format-matrix-profile-current.txt",
        &[
            "dogfood file-format matrix passed: json parquet xml xlsx compat-json compat-sg",
            "readiness promotion profile ok: file-format-matrix (supported)",
            "EXIT: 0",
        ],
        CURRENT_EVIDENCE_NOT_BEFORE,
    ),
    current_evidence(
        "cache-regression",
        "evidence/final/2026-05-22-cache-regression-profile-current.txt",
        &[
            "dogfood cache regression passed",
            "readiness promotion profile ok: cache-regression (supported)",
            "EXIT: 0",
        ],
        CURRENT_EVIDENCE_NOT_BEFORE,
    ),
    current_evidence(
        "native-cli-subcommands",
        "evidence/final/2026-05-22-native-cli-subcommands-profile-current.txt",
        &[
            "dogfood native CLI subcommands passed",
            "readiness promotion profile ok: native-cli-subcommands (supported)",
            "EXIT: 0",
        ],
        CURRENT_EVIDENCE_NOT_BEFORE,
    ),
    current_evidence(
        "native-rpc",
        "evidence/final/2026-05-22-native-rpc-profile-current.txt",
        &[
            "dogfood native RPC passed: daemon mcp-bridge agent-session local-iroh fail-closed-boundaries",
            "readiness promotion profile ok: native-rpc (supported)",
            "EXIT: 0",
        ],
        CURRENT_EVIDENCE_NOT_BEFORE,
    ),
    current_evidence(
        "optional-expensive",
        "evidence/final/2026-10-02-optional-expensive-omp-current-summary.txt",
        &[
            "dogfood vm/app matrix passed: 1 target(s)",
            "dogfood browser matrix passed: 1 configured target(s): desktop-omp-1280x800",
            "dogfood optional-expensive aggregate passed: vm-app-matrix browser-matrix",
            "readiness promotion profile ok: optional-expensive (supported)",
            "EXIT: 0",
        ],
        "2026-10-02",
    ),
    archived_evidence(
        "p2p-networking",
        ".cairn/archive/2026-05-08-add-p2p-networking-promotion-gate/evidence/two-peer-p2p/p2p-summary.json",
        &["local-iroh-two-peer-agent-rpc-no-relay", "no-relay"],
    ),
    current_evidence(
        "public-production",
        "evidence/final/2026-05-26-dogfood-tag-public-boundary-run.txt",
        &[
            "exact_tag=dogfood-2026-05-26",
            "profile_exit=127",
            "public-production profile fail-closed: PASS",
            "VERDICT: PASS dogfood tag basic smoke passed; rollback/upgrade/migration evidence remains necessary but not sufficient; public-production remains unsupported-fail-closed",
        ],
        CURRENT_EVIDENCE_NOT_BEFORE,
    ),
];

fn main() -> ExitCode {
    let result = match std::env::args().nth(1).as_deref() {
        Some("--self-test-stale-evidence") => self_test_stale_evidence(),
        Some(flag) => Err(anyhow!("unknown argument: {flag}")),
        None => run(),
    };

    match result {
        Ok(()) => {
            println!(
                "dogfood readiness evidence index passed: {} profiles",
                EVIDENCE.len()
            );
            ExitCode::from(OK)
        }
        Err(error) => {
            eprintln!("dogfood readiness evidence index failed: {error:#}");
            ExitCode::from(FAIL)
        }
    }
}

fn run() -> Result<()> {
    let repo = repo_root()?;
    let manifest = read_manifest(&repo)?;
    validate_manifest_rules(&manifest)?;
    validate_supported_profiles(&repo, &manifest)?;
    validate_public_production_boundary(&repo, &manifest)?;
    validate_bounded_p2p_boundary(&repo)?;
    validate_final_evidence_dir(&repo)?;
    Ok(())
}

fn repo_root() -> Result<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .context("running git rev-parse --show-toplevel")?;
    if !output.status.success() {
        bail!("git rev-parse --show-toplevel failed");
    }
    let root = String::from_utf8(output.stdout).context("repo root was not utf-8")?;
    Ok(PathBuf::from(root.trim()))
}

fn read_manifest(repo: &Path) -> Result<ReadinessManifest> {
    let path = repo.join(PROFILE_MANIFEST);
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

fn validate_manifest_rules(manifest: &ReadinessManifest) -> Result<()> {
    for rule in [
        "supported_requires_executable_gate_or_archived_evidence",
        "unsupported_profiles_must_fail_closed",
        "blocked_profiles_must_not_pass_as_promotion_evidence",
        "public_production_must_not_be_inferred_from_dogfood",
    ] {
        if manifest.support_claim_rules.get(rule) != Some(&true) {
            bail!("support claim rule must remain true: {rule}");
        }
    }
    Ok(())
}

fn validate_supported_profiles(repo: &Path, manifest: &ReadinessManifest) -> Result<()> {
    let mut evidenced_profiles = BTreeSet::new();
    for expected in EVIDENCE {
        evidenced_profiles.insert(expected.profile);
        validate_evidence_file(repo, expected)?;
    }

    for (name, profile) in &manifest.profiles {
        validate_profile_shape(repo, name, profile)?;
        if profile.status == "supported" && !evidenced_profiles.contains(name.as_str()) {
            bail!("supported profile lacks indexed evidence: {name}");
        }
        if profile.required_by_default && name != "default-local" {
            bail!("only default-local may be required by default: {name}");
        }
    }
    Ok(())
}

fn validate_profile_shape(repo: &Path, name: &str, profile: &Profile) -> Result<()> {
    if profile.surfaces.is_empty() || profile.surfaces.iter().any(String::is_empty) {
        bail!("profile {name} must list non-empty surfaces");
    }
    match profile.status.as_str() {
        "supported" => {
            let gate = profile
                .gate
                .as_deref()
                .with_context(|| format!("supported profile {name} needs gate"))?;
            let gate_path = repo.join(gate);
            if !gate_path.exists() {
                bail!("supported profile {name} gate missing: {gate}");
            }
            if profile.blocker_gate.is_some() {
                bail!("supported profile {name} must not have blocker_gate");
            }
        }
        "unsupported-fail-closed" => {
            if profile.gate.is_some() {
                bail!("unsupported profile {name} must not have passable gate");
            }
        }
        other => bail!("profile {name} has unsupported status in evidence index: {other}"),
    }
    Ok(())
}

fn validate_evidence_file(repo: &Path, expected: &EvidenceExpectation) -> Result<()> {
    validate_evidence_freshness(expected)?;

    let path = repo.join(expected.path);
    let text = fs::read_to_string(&path)
        .with_context(|| format!("required indexed evidence for {} unavailable: {}", expected.profile, path.display()))?;
    for marker in expected.markers {
        if !text.contains(marker) {
            bail!(
                "evidence {} for {} missing marker {marker:?}",
                expected.path,
                expected.profile
            );
        }
    }
    Ok(())
}

fn validate_evidence_freshness(expected: &EvidenceExpectation) -> Result<()> {
    match expected.freshness {
        EvidenceFreshness::CurrentSupportedProfile { not_before } => {
            let receipt_date = evidence_path_date(expected.path).with_context(|| {
                format!(
                    "current evidence for {} must include YYYY-MM-DD receipt date in path {}",
                    expected.profile, expected.path
                )
            })?;
            if receipt_date < not_before {
                bail!(
                    "stale current-profile evidence for {}: {} has receipt date {receipt_date}, expected not before {not_before}",
                    expected.profile,
                    expected.path
                );
            }
        }
        EvidenceFreshness::ArchivedDurableBoundary => {
            if !expected.path.contains("openspec/changes/archive/")
                && !expected.path.contains(".cairn/archive/")
            {
                bail!(
                    "archived durable evidence for {} must live under openspec/changes/archive/ or .cairn/archive/: {}",
                    expected.profile,
                    expected.path
                );
            }
        }
    }
    Ok(())
}

fn evidence_path_date(path: &str) -> Option<&str> {
    path.split('/')
        .filter_map(|part| part.get(..10))
        .find(|prefix| is_iso_date_prefix(prefix))
}

fn is_iso_date_prefix(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| matches!(index, 4 | 7) || byte.is_ascii_digit())
}

fn self_test_stale_evidence() -> Result<()> {
    let stale = current_evidence(
        "stale-fixture",
        "evidence/final/2026-05-08-stale-profile-fixture.txt",
        &["EXIT: 0"],
        CURRENT_EVIDENCE_NOT_BEFORE,
    );

    let error = validate_evidence_freshness(&stale)
        .expect_err("stale current-profile fixture must be rejected");
    let message = error.to_string();
    if !message.contains("stale-fixture") || !message.contains("2026-05-08") {
        bail!("stale self-test produced unhelpful diagnostic: {message}");
    }

    let archived = archived_evidence(
        "archived-fixture",
        "openspec/changes/archive/2026-05-08-fixture/evidence/receipt.txt",
        &["archived"],
    );
    validate_evidence_freshness(&archived)?;

    println!("stale evidence freshness self-test passed");
    Ok(())
}

fn validate_public_production_boundary(repo: &Path, manifest: &ReadinessManifest) -> Result<()> {
    let profile = manifest
        .profiles
        .get("public-production")
        .context("missing public-production profile")?;
    if profile.status != "unsupported-fail-closed" || profile.gate.is_some() {
        bail!("public-production must remain unsupported-fail-closed without passable gate");
    }
    let support =
        fs::read_to_string(repo.join(SUPPORT_MATRIX)).context("reading support matrix")?;
    if !support.contains("public-production` profile remains `unsupported-fail-closed`") {
        bail!("support matrix must preserve public-production fail-closed statement");
    }
    Ok(())
}

fn validate_bounded_p2p_boundary(repo: &Path) -> Result<()> {
    let support =
        fs::read_to_string(repo.join(SUPPORT_MATRIX)).context("reading support matrix")?;
    let required = [
        "local-iroh-two-peer-agent-rpc-no-relay",
        "no-relay",
        "unlisted relay/NAT traversal/distributed modes remain unsupported",
    ];
    for phrase in required {
        if !support.contains(phrase) {
            bail!("support matrix must preserve bounded P2P caveat: {phrase}");
        }
    }
    Ok(())
}

fn validate_final_evidence_dir(repo: &Path) -> Result<()> {
    let dir = repo.join(FINAL_EVIDENCE_DIR);
    if !dir.is_dir() {
        bail!("missing final evidence dir: {}", dir.display());
    }
    let expected = EVIDENCE
        .iter()
        .filter_map(|item| item.path.strip_prefix("evidence/final/"))
        .collect::<BTreeSet<_>>();
    for name in expected {
        let path = dir.join(name);
        if !path.exists() {
            bail!("missing final evidence file: {}", path.display());
        }
    }
    Ok(())
}
