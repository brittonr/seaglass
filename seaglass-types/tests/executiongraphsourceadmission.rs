#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
// Source-admission tests keep execution-graph publication identities distinct.
// r[verify pipeline-engine.choregraph-publication-identity-reconciliation]
// r[verify pipeline-engine.choregraph-publication-identity-reconciliation.scenario.admitted]
// r[verify pipeline-engine.choregraph-publication-identity-reconciliation.scenario.blocked]
// r[verify pipeline-engine.choregraph-publication-identity-reconciliation.scenario.conflated]
// r[verify pipeline-engine.choregraph-publication-identity-reconciliation.scenario.license-blocked]
// r[verify pipeline-engine.choregraph-publication-identity-reconciliation.scenario.parity]
// r[verify pipeline-execution.radicle-execution-graph-source.admission.scenario.unavailable]
// r[verify pipeline-execution.radicle-execution-graph-source.compatibility.scenario.duplicate]
// r[verify pipeline-execution.radicle-execution-graph-source.cutover.scenario.rollback]

static ADMISSION_SOURCE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    workspace_source("evidence/radicle/execution-graph-source-admission-v1.json")
});
static CARGO_SOURCE: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| workspace_source("seaglass-types/Cargo.toml"));
static CARGO_LOCK_SOURCE: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| workspace_source("Cargo.lock"));
static FLAKE_SOURCE: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| workspace_source("flake.nix"));
static FLAKE_LOCK_SOURCE: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| workspace_source("flake.lock"));

const EXPECTED_SCHEMA_VERSION: u64 = 1;
const EXPECTED_SEED_COUNT: u64 = 2;
const NOT_FOUND_STATUS: u64 = 404;
const EXPECTED_RID: &str = "rad:z2oYsb9jGTyp68BKYhzpivY1eK58a";
const EXPECTED_REVISION: &str = "03736f1ec46c377ff86b451260ad68aa70ff3b0b";
const EXPECTED_ARCHIVE_BLAKE3: &str =
    "4b5aa3756369236fc82fbbf501d35993cfa208f142694cdd30ca370d6241192c";
const EXPECTED_LICENSE: &str = "AGPL-3.0-or-later";
const EXPECTED_HTTPS_URL: &str = "https://git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a.git";
const EXPECTED_NAR_HASH: &str = "sha256-SzdJGsS631Hk3CbPLThz+2YPgvdoB1cXb3BPusJTX8I=";
const EXPECTED_CARGO_PIN: &str = "seaglass-execution-graph = { package = \"execution-graph-core\", git = \"https://git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a.git\", rev = \"03736f1ec46c377ff86b451260ad68aa70ff3b0b\" }";
const EXPECTED_LOCK_SOURCE: &str = "git+https://git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a.git?rev=03736f1ec46c377ff86b451260ad68aa70ff3b0b#03736f1ec46c377ff86b451260ad68aa70ff3b0b";
const EXPECTED_FLAKE_PIN: &str = "url = \"git+https://git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a.git?rev=03736f1ec46c377ff86b451260ad68aa70ff3b0b\";";
const FORBIDDEN_GITHUB_SOURCE: &str = "github.com/OnixResearch/execution-graph";
const FORBIDDEN_SIBLING_SOURCE: &str = "../execution-graph";

const ISSUE_RECEIPT: &str = "source.receipt";
const ISSUE_MANIFEST: &str = "source.cargo_manifest";
const ISSUE_CARGO_LOCK: &str = "source.cargo_lock";
const ISSUE_FLAKE: &str = "source.flake";
const ISSUE_FLAKE_LOCK: &str = "source.flake_lock";
const ISSUE_DUPLICATE_SOURCE: &str = "source.duplicate_embedded_core";

#[derive(Clone, Copy)]
struct AdmissionInputs<'a> {
    receipt: &'a str,
    cargo: &'a str,
    cargo_lock: &'a str,
    flake: &'a str,
    flake_lock: &'a str,
    embedded_source_present: bool,
}

fn current_inputs() -> AdmissionInputs<'static> {
    AdmissionInputs {
        receipt: ADMISSION_SOURCE.as_str(),
        cargo: CARGO_SOURCE.as_str(),
        cargo_lock: CARGO_LOCK_SOURCE.as_str(),
        flake: FLAKE_SOURCE.as_str(),
        flake_lock: FLAKE_LOCK_SOURCE.as_str(),
        embedded_source_present: false,
    }
}

fn workspace_source(relative_path: &str) -> String {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let Some(workspace_root) = manifest_dir.parent() else {
        assert!(
            false,
            "seaglass-types manifest must have a workspace parent"
        );
        return String::new();
    };
    match std::fs::read_to_string(workspace_root.join(relative_path)) {
        Ok(source) => source,
        Err(error) => {
            assert!(
                false,
                "workspace admission source must be readable: {error}"
            );
            String::new()
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Serde JSON parsing and pointer traversal are not const-compatible"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "pure receipt predicate reports policy state while test-shell callers own assertions"
    )
)]
fn receipt_matches(source: &str) -> bool {
    let Ok(receipt) = serde_json::from_str::<serde_json::Value>(source) else {
        return false;
    };

    receipt
        .pointer("/schema_version")
        .and_then(serde_json::Value::as_u64)
        == Some(EXPECTED_SCHEMA_VERSION)
        && receipt
            .pointer("/receipt_type")
            .and_then(serde_json::Value::as_str)
            == Some("seaglass.radicle-execution-graph-source-admission.v1")
        && receipt
            .pointer("/status")
            .and_then(serde_json::Value::as_str)
            == Some("accepted")
        && receipt
            .pointer("/repository/rid")
            .and_then(serde_json::Value::as_str)
            == Some(EXPECTED_RID)
        && receipt
            .pointer("/repository/reviewed_commit")
            .and_then(serde_json::Value::as_str)
            == Some(EXPECTED_REVISION)
        && receipt
            .pointer("/repository/source_archive_blake3")
            .and_then(serde_json::Value::as_str)
            == Some(EXPECTED_ARCHIVE_BLAKE3)
        && receipt
            .pointer("/repository/license")
            .and_then(serde_json::Value::as_str)
            == Some(EXPECTED_LICENSE)
        && receipt
            .pointer("/sources/cargo_git")
            .and_then(serde_json::Value::as_str)
            == Some(EXPECTED_HTTPS_URL)
        && receipt
            .pointer("/sources/cargo_locked_source")
            .and_then(serde_json::Value::as_str)
            == Some(EXPECTED_LOCK_SOURCE)
        && receipt
            .pointer("/sources/nix_nar_hash")
            .and_then(serde_json::Value::as_str)
            == Some(EXPECTED_NAR_HASH)
        && receipt
            .pointer("/availability/seed_count")
            .and_then(serde_json::Value::as_u64)
            == Some(EXPECTED_SEED_COUNT)
        && receipt
            .pointer("/availability/receive_pack_status")
            .and_then(serde_json::Value::as_u64)
            == Some(NOT_FOUND_STATUS)
        && receipt
            .pointer("/availability/unknown_rid_status")
            .and_then(serde_json::Value::as_u64)
            == Some(NOT_FOUND_STATUS)
        && receipt
            .pointer("/availability/github_fallback_configured")
            .and_then(serde_json::Value::as_bool)
            == Some(false)
        && !source.contains(FORBIDDEN_GITHUB_SOURCE)
        && !source.contains(FORBIDDEN_SIBLING_SOURCE)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Serde JSON parsing and pointer traversal are not const-compatible"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "pure lockfile predicate reports policy state while test-shell callers own assertions"
    )
)]
fn flake_lock_matches(source: &str) -> bool {
    let Ok(lock) = serde_json::from_str::<serde_json::Value>(source) else {
        return false;
    };
    let Some(node) = lock.pointer("/nodes/execution-graph") else {
        return false;
    };

    node.pointer("/locked/rev")
        .and_then(serde_json::Value::as_str)
        == Some(EXPECTED_REVISION)
        && node
            .pointer("/locked/url")
            .and_then(serde_json::Value::as_str)
            == Some(EXPECTED_HTTPS_URL)
        && node
            .pointer("/locked/narHash")
            .and_then(serde_json::Value::as_str)
            == Some(EXPECTED_NAR_HASH)
        && node
            .pointer("/locked/type")
            .and_then(serde_json::Value::as_str)
            == Some("git")
        && node
            .pointer("/original/rev")
            .and_then(serde_json::Value::as_str)
            == Some(EXPECTED_REVISION)
        && node
            .pointer("/original/url")
            .and_then(serde_json::Value::as_str)
            == Some(EXPECTED_HTTPS_URL)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "BTreeSet issue collection and source iteration are not const-compatible"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional policy core returns issue facts while test-shell callers own assertions"
    )
)]
fn validate_source(inputs: AdmissionInputs<'_>) -> std::collections::BTreeSet<&'static str> {
    let mut issues = std::collections::BTreeSet::new();

    if !receipt_matches(inputs.receipt) {
        issues.insert(ISSUE_RECEIPT);
    }
    let is_cargo_pin_missing = !inputs
        .cargo
        .lines()
        .any(|line| line.trim() == EXPECTED_CARGO_PIN);
    let is_cargo_path_override = inputs.cargo.contains("seaglass-execution-graph = { path =");
    let is_cargo_github_source = inputs.cargo.contains(FORBIDDEN_GITHUB_SOURCE);
    let is_cargo_sibling_source = inputs.cargo.contains(FORBIDDEN_SIBLING_SOURCE);
    if is_cargo_pin_missing {
        issues.insert(ISSUE_MANIFEST);
    }
    if is_cargo_path_override {
        issues.insert(ISSUE_MANIFEST);
    }
    if is_cargo_github_source {
        issues.insert(ISSUE_MANIFEST);
    }
    if is_cargo_sibling_source {
        issues.insert(ISSUE_MANIFEST);
    }
    if !inputs.cargo_lock.contains(EXPECTED_LOCK_SOURCE)
        || inputs.cargo_lock.contains(FORBIDDEN_GITHUB_SOURCE)
    {
        issues.insert(ISSUE_CARGO_LOCK);
    }
    if !inputs.flake.contains(EXPECTED_FLAKE_PIN) || !inputs.flake.contains("execution-graph,") {
        issues.insert(ISSUE_FLAKE);
    }
    if !flake_lock_matches(inputs.flake_lock) {
        issues.insert(ISSUE_FLAKE_LOCK);
    }
    if inputs.embedded_source_present {
        issues.insert(ISSUE_DUPLICATE_SOURCE);
    }

    issues
}

struct Replacement<'a> {
    source: &'a str,
    old: &'a str,
    new: &'a str,
}

fn replace_once(replacement: Replacement<'_>) -> String {
    assert!(
        replacement.source.contains(replacement.old),
        "negative fixture must replace an existing value"
    );
    replacement
        .source
        .replacen(replacement.old, replacement.new, 1)
}

#[path = "executiongraphsourceadmission/cases.rs"]
mod cases;
