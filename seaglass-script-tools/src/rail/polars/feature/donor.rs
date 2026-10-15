use std::collections::BTreeSet;

use serde::Deserialize;

const REQUIRED_PATCHED_CRATE: &str = "polars-io";
const WORKSPACE_OWNER: &str = "workspace";
const BROAD_WORKSPACE_ALL_TARGETS: &str = "--workspace -- --all-targets";
const PACKAGE_SHORT_FLAG_PREFIX: &str = "-p ";
const PACKAGE_LONG_FLAG_PREFIX: &str = "--package ";
const PACKAGE_EXPR_PREFIX: &str = "package(";
const PACKAGE_EXPR_SUFFIX: &str = ")";
const REQUIRED_NEGATIVE_MISSING_DONOR: &str = "missing-donor";
const REQUIRED_NEGATIVE_UNKNOWN_DONOR: &str = "unknown-donor";
const REQUIRED_NEGATIVE_TARGET_MISMATCH: &str = "target-mismatch";
const REQUIRED_NEGATIVE_BROAD_WORKSPACE: &str = "broad-workspace-fallback";
const DIAGNOSTIC_UNKNOWN_CRATE: &str = "unknown-crate";
const DIAGNOSTIC_MISSING_DONOR: &str = "missing-donor";
const DIAGNOSTIC_UNSUPPORTED_TARGET: &str = "unsupported-target";
const DIAGNOSTIC_BROAD_WORKSPACE: &str = "broad-workspace-fallback";
const DIAGNOSTIC_MISSING_PATCH_POLICY: &str = "missing-patched-polars-policy";
const DIAGNOSTIC_MISSING_FAILURE_CLASSIFICATION: &str = "missing-failure-classification";

const ALLOWED_EDGE_CLASSIFICATIONS: &[&str] = &[
    "selected-crate-requirement",
    "donor-root-requirement",
    "target-specific-workaround",
    "patched-polars-policy",
    "compatibility",
    "owner-gap",
    "test-only",
    "unrelated-blocker",
];

const REQUIRED_FAILURE_CLASSIFICATIONS: &[&str] = &[
    "selected-crate-regression",
    "donor-resolution-failure",
    "patched-polars-blocker",
    "unrelated-workspace-noise",
];

const REQUIRED_NEGATIVE_CHECKS: &[&str] = &[
    REQUIRED_NEGATIVE_MISSING_DONOR,
    REQUIRED_NEGATIVE_UNKNOWN_DONOR,
    REQUIRED_NEGATIVE_TARGET_MISMATCH,
    REQUIRED_NEGATIVE_BROAD_WORKSPACE,
];

#[derive(Clone, Debug, Deserialize)]
pub struct RailManifest {
    pub schema_version: String,
    pub inventory: Inventory,
    pub rails: Vec<Rail>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Inventory {
    pub workspace_crates: Vec<String>,
    pub supported_targets: Vec<String>,
    pub patched_crates: Vec<PatchedCrate>,
    pub reviewed_manifests: Vec<ManifestReview>,
    pub feature_owners: Vec<FeatureOwner>,
    pub known_donor_root_commands: Vec<KnownDonorCommand>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PatchedCrate {
    pub crate_name: String,
    pub path: String,
    pub classification: String,
    pub rationale: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ManifestReview {
    pub path: String,
    pub package: String,
    pub dependency: String,
    pub features: Vec<String>,
    pub target_cfgs: Vec<String>,
    pub classification: String,
    pub rationale: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FeatureOwner {
    pub package: String,
    pub dependency: String,
    pub features: Vec<String>,
    pub target_cfgs: Vec<String>,
    pub classification: String,
    pub rationale: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct KnownDonorCommand {
    pub name: String,
    pub command: String,
    pub classification: String,
    pub evidence: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Rail {
    pub name: String,
    pub capability: String,
    pub package_expression: String,
    pub selected_packages: Vec<String>,
    pub target: String,
    pub target_cfg_assumptions: Vec<String>,
    pub donors: Vec<Donor>,
    pub command: String,
    pub command_source: String,
    pub command_scope: String,
    pub disallowed_broad_fallbacks: Vec<String>,
    pub patched_crate_policy: String,
    pub expected_output_shape: String,
    pub known_blockers: Vec<KnownBlocker>,
    pub failure_modes: Vec<FailureMode>,
    pub positive_checks: Vec<FixtureCheck>,
    pub negative_checks: Vec<FixtureCheck>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Donor {
    pub package: String,
    pub dependency: String,
    pub features: Vec<String>,
    pub classification: String,
    pub rationale: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct KnownBlocker {
    pub category: String,
    pub signature: String,
    pub next_best_check: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FailureMode {
    pub category: String,
    pub diagnostic: String,
    pub evidence_rule: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FixtureCheck {
    pub id: String,
    pub kind: String,
    pub proves: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationReport {
    pub diagnostics: Vec<Diagnostic>,
    pub commands: Vec<(String, String)>,
}

impl ValidationReport {
    fn new() -> Self {
        Self {
            diagnostics: Vec::new(),
            commands: Vec::new(),
        }
    }

    pub fn is_success(&self) -> bool {
        self.diagnostics.is_empty()
    }

    fn push(&mut self, code: &'static str, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic {
            code,
            message: message.into(),
        });
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfTestReport {
    pub is_success: bool,
    pub lines: Vec<String>,
}

struct FixtureCase {
    name: &'static str,
    manifest: RailManifest,
    should_pass: bool,
    expected_code: Option<&'static str>,
}

pub fn validate_manifest(manifest: &RailManifest) -> ValidationReport {
    let mut report = ValidationReport::new();
    validate_nonempty(&mut report, "schema-version", &manifest.schema_version);

    let workspace_crates = set_from(&manifest.inventory.workspace_crates);
    let supported_targets = set_from(&manifest.inventory.supported_targets);
    validate_inventory(manifest, &workspace_crates, &mut report);

    if manifest.rails.is_empty() {
        report.push("missing-rail", "no Polars feature donor rails are declared");
    }

    for rail in &manifest.rails {
        validate_rail(
            rail,
            &workspace_crates,
            &supported_targets,
            manifest,
            &mut report,
        );
        report
            .commands
            .push((rail.name.clone(), rail.command.clone()));
    }

    report
}

pub fn render_validation_report(report: &ValidationReport) -> String {
    if report.is_success() {
        let mut lines = vec!["OK: Polars feature donor rail metadata is valid".to_string()];
        lines.push(format!("validated-rails: {}", report.commands.len()));
        for (name, command) in &report.commands {
            lines.push(format!("command[{name}]: {command}"));
        }
        lines.join("\n")
    } else {
        let mut lines = vec![format!(
            "FAIL: {} Polars feature donor rail metadata diagnostic(s)",
            report.diagnostics.len()
        )];
        for diagnostic in &report.diagnostics {
            lines.push(format!("- [{}] {}", diagnostic.code, diagnostic.message));
        }
        lines.join("\n")
    }
}

pub fn render_commands(report: &ValidationReport) -> String {
    report
        .commands
        .iter()
        .map(|(name, command)| format!("{name}: {command}"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn run_self_tests() -> SelfTestReport {
    let cases = self_test_cases();
    let mut lines = Vec::new();
    let mut is_success = true;

    for case in cases {
        let report = validate_manifest(&case.manifest);
        let case_passed = fixture_matches(&case, &report);
        if case_passed {
            lines.push(format!("PASS {}", case.name));
        } else {
            is_success = false;
            lines.push(format!("FAIL {}", case.name));
            lines.push(render_validation_report(&report));
        }
    }

    SelfTestReport { is_success, lines }
}

pub fn render_self_test_report(report: &SelfTestReport) -> String {
    let mut lines = Vec::new();
    if report.is_success {
        lines.push("OK: Polars feature donor rail positive/negative fixtures passed".to_string());
    } else {
        lines.push("FAIL: Polars feature donor rail fixture regression".to_string());
    }
    lines.extend(report.lines.clone());
    lines.join("\n")
}

fn validate_inventory(
    manifest: &RailManifest,
    workspace_crates: &BTreeSet<String>,
    report: &mut ValidationReport,
) {
    validate_unique(
        report,
        "workspace-crate",
        &manifest.inventory.workspace_crates,
    );
    validate_unique(
        report,
        "supported-target",
        &manifest.inventory.supported_targets,
    );

    if workspace_crates.is_empty() {
        report.push(
            "missing-workspace-crates",
            "workspace crate inventory is empty",
        );
    }
    if manifest.inventory.supported_targets.is_empty() {
        report.push("missing-targets", "supported target inventory is empty");
    }

    let has_required_patch = manifest
        .inventory
        .patched_crates
        .iter()
        .any(|patch| patch.crate_name == REQUIRED_PATCHED_CRATE);
    if !has_required_patch {
        report.push(
            DIAGNOSTIC_MISSING_PATCH_POLICY,
            format!("patched crate inventory must include {REQUIRED_PATCHED_CRATE}"),
        );
    }

    for patch in &manifest.inventory.patched_crates {
        validate_nonempty(report, "patched-crate", &patch.crate_name);
        validate_nonempty(report, "patched-crate-path", &patch.path);
        validate_allowed_classification(report, &patch.classification);
        validate_nonempty(report, "patched-crate-rationale", &patch.rationale);
    }

    if manifest.inventory.reviewed_manifests.is_empty() {
        report.push(
            "missing-reviewed-manifests",
            "reviewed manifest inventory is empty",
        );
    }
    for review in &manifest.inventory.reviewed_manifests {
        validate_manifest_review(review, workspace_crates, report);
    }

    if manifest.inventory.feature_owners.is_empty() {
        report.push("missing-feature-owners", "feature owner inventory is empty");
    }
    for owner in &manifest.inventory.feature_owners {
        validate_feature_owner(owner, workspace_crates, report);
    }

    if manifest.inventory.known_donor_root_commands.is_empty() {
        report.push(
            "missing-known-donor-commands",
            "known donor-root command inventory is empty",
        );
    }
    for command in &manifest.inventory.known_donor_root_commands {
        validate_nonempty(report, "known-command-name", &command.name);
        validate_nonempty(report, "known-command-text", &command.command);
        validate_allowed_classification(report, &command.classification);
        validate_nonempty(report, "known-command-evidence", &command.evidence);
    }
}

fn validate_manifest_review(
    review: &ManifestReview,
    workspace_crates: &BTreeSet<String>,
    report: &mut ValidationReport,
) {
    validate_nonempty(report, "review-path", &review.path);
    validate_package(report, workspace_crates, &review.package);
    validate_nonempty(report, "review-dependency", &review.dependency);
    validate_nonempty(report, "review-rationale", &review.rationale);
    validate_allowed_classification(report, &review.classification);
    if review.target_cfgs.is_empty() {
        report.push(
            "missing-target-cfg",
            format!("review for {} lacks target cfg assumptions", review.path),
        );
    }
    if review.features.is_empty() && review.dependency != "patch.crates-io" {
        report.push(
            "missing-feature-selection",
            format!(
                "review for {}:{} has no feature selections",
                review.path, review.dependency
            ),
        );
    }
}

fn validate_feature_owner(
    owner: &FeatureOwner,
    workspace_crates: &BTreeSet<String>,
    report: &mut ValidationReport,
) {
    validate_package(report, workspace_crates, &owner.package);
    validate_nonempty(report, "feature-owner-dependency", &owner.dependency);
    validate_nonempty(report, "feature-owner-rationale", &owner.rationale);
    validate_allowed_classification(report, &owner.classification);
    if owner.features.is_empty() {
        report.push(
            "missing-owned-features",
            format!(
                "{}:{} does not list owned features",
                owner.package, owner.dependency
            ),
        );
    }
    if owner.target_cfgs.is_empty() {
        report.push(
            "missing-feature-owner-target",
            format!(
                "{}:{} does not list target cfgs",
                owner.package, owner.dependency
            ),
        );
    }
}

fn validate_rail(
    rail: &Rail,
    workspace_crates: &BTreeSet<String>,
    supported_targets: &BTreeSet<String>,
    manifest: &RailManifest,
    report: &mut ValidationReport,
) {
    validate_nonempty(report, "rail-name", &rail.name);
    validate_nonempty(report, "rail-capability", &rail.capability);
    validate_nonempty(report, "package-expression", &rail.package_expression);
    validate_nonempty(report, "command-source", &rail.command_source);
    validate_nonempty(report, "command-scope", &rail.command_scope);
    validate_nonempty(report, "expected-output-shape", &rail.expected_output_shape);
    validate_nonempty(report, "patched-crate-policy", &rail.patched_crate_policy);

    if rail.patched_crate_policy.is_empty() {
        report.push(
            DIAGNOSTIC_MISSING_PATCH_POLICY,
            format!("rail {} hides patched Polars policy", rail.name),
        );
    }

    if rail.selected_packages.is_empty() {
        report.push(
            "missing-selected-package",
            format!("rail {} has no selected packages", rail.name),
        );
    }
    for package in &rail.selected_packages {
        validate_package(report, workspace_crates, package);
        if !command_mentions_package(&rail.command, package) {
            report.push(
                "command-missing-selected-package",
                format!(
                    "rail {} command does not visibly select {package}",
                    rail.name
                ),
            );
        }
    }

    if !supported_targets.contains(&rail.target) {
        report.push(
            DIAGNOSTIC_UNSUPPORTED_TARGET,
            format!(
                "rail {} target {} is not supported by metadata",
                rail.name, rail.target
            ),
        );
    }
    if rail.target_cfg_assumptions.is_empty() {
        report.push(
            "missing-target-assumption",
            format!("rail {} has no target cfg assumptions", rail.name),
        );
    }

    validate_donors(rail, workspace_crates, manifest, report);
    validate_command_scope(rail, report);
    validate_failure_modes(rail, report);
    validate_fixture_checks(rail, report);
}

fn validate_donors(
    rail: &Rail,
    workspace_crates: &BTreeSet<String>,
    manifest: &RailManifest,
    report: &mut ValidationReport,
) {
    if rail.donors.is_empty() {
        report.push(
            DIAGNOSTIC_MISSING_DONOR,
            format!("rail {} declares no donor roots", rail.name),
        );
    }

    for donor in &rail.donors {
        validate_package(report, workspace_crates, &donor.package);
        validate_nonempty(report, "donor-dependency", &donor.dependency);
        validate_nonempty(report, "donor-rationale", &donor.rationale);
        validate_allowed_classification(report, &donor.classification);
        if donor.features.is_empty() {
            report.push(
                "missing-donor-features",
                format!(
                    "donor {}:{} declares no provided features",
                    donor.package, donor.dependency
                ),
            );
        }
        if !command_mentions_package(&rail.command, &donor.package) {
            report.push(
                "command-missing-donor",
                format!(
                    "rail {} command does not visibly include donor {}",
                    rail.name, donor.package
                ),
            );
        }
        if !has_matching_feature_owner(manifest, donor) {
            report.push(
                "feature-owner-missing",
                format!(
                    "donor {}:{} is not backed by feature owner inventory",
                    donor.package, donor.dependency
                ),
            );
        }
    }
}

fn validate_command_scope(rail: &Rail, report: &mut ValidationReport) {
    validate_nonempty(report, "command", &rail.command);
    let scoped_packages = scoped_packages(rail);
    if is_broad_workspace_fallback(&rail.command, &scoped_packages) {
        report.push(
            DIAGNOSTIC_BROAD_WORKSPACE,
            format!(
                "rail {} command can widen to an unbounded workspace fallback",
                rail.name
            ),
        );
    }
    if rail.disallowed_broad_fallbacks.is_empty() {
        report.push(
            "missing-disallowed-fallbacks",
            format!(
                "rail {} does not declare disallowed broad fallback patterns",
                rail.name
            ),
        );
    }
    for fallback in &rail.disallowed_broad_fallbacks {
        validate_nonempty(report, "disallowed-fallback", fallback);
        if !fallback.is_empty() && rail.command.contains(fallback) {
            report.push(
                DIAGNOSTIC_BROAD_WORKSPACE,
                format!(
                    "rail {} command contains disallowed fallback pattern {fallback}",
                    rail.name
                ),
            );
        }
    }
}

fn validate_failure_modes(rail: &Rail, report: &mut ValidationReport) {
    if rail.known_blockers.is_empty() {
        report.push(
            "missing-known-blockers",
            format!("rail {} has no known blockers", rail.name),
        );
    }
    let mut categories = BTreeSet::new();
    for blocker in &rail.known_blockers {
        validate_nonempty(report, "known-blocker-category", &blocker.category);
        validate_nonempty(report, "known-blocker-signature", &blocker.signature);
        validate_nonempty(report, "known-blocker-next-check", &blocker.next_best_check);
        categories.insert(blocker.category.clone());
    }

    if rail.failure_modes.is_empty() {
        report.push(
            "missing-failure-modes",
            format!("rail {} has no failure modes", rail.name),
        );
    }
    for mode in &rail.failure_modes {
        validate_nonempty(report, "failure-category", &mode.category);
        validate_nonempty(report, "failure-diagnostic", &mode.diagnostic);
        validate_nonempty(report, "failure-evidence-rule", &mode.evidence_rule);
        categories.insert(mode.category.clone());
    }

    for required in REQUIRED_FAILURE_CLASSIFICATIONS {
        if !categories.contains(*required) {
            report.push(
                DIAGNOSTIC_MISSING_FAILURE_CLASSIFICATION,
                format!("rail {} lacks failure classification {required}", rail.name),
            );
        }
    }
}

fn validate_fixture_checks(rail: &Rail, report: &mut ValidationReport) {
    if rail.positive_checks.is_empty() {
        report.push(
            "missing-positive-check",
            format!("rail {} has no positive checks", rail.name),
        );
    }
    for check in &rail.positive_checks {
        validate_fixture_check(check, report);
    }

    if rail.negative_checks.is_empty() {
        report.push(
            "missing-negative-check",
            format!("rail {} has no negative checks", rail.name),
        );
    }
    let negative_ids = rail
        .negative_checks
        .iter()
        .map(|check| check.id.clone())
        .collect::<BTreeSet<_>>();
    for check in &rail.negative_checks {
        validate_fixture_check(check, report);
    }
    for required in REQUIRED_NEGATIVE_CHECKS {
        if !negative_ids.contains(*required) {
            report.push(
                "missing-negative-fixture",
                format!("rail {} lacks negative fixture {required}", rail.name),
            );
        }
    }
}

fn validate_fixture_check(check: &FixtureCheck, report: &mut ValidationReport) {
    validate_nonempty(report, "fixture-id", &check.id);
    validate_nonempty(report, "fixture-kind", &check.kind);
    validate_nonempty(report, "fixture-proof", &check.proves);
}

fn validate_package(
    report: &mut ValidationReport,
    workspace_crates: &BTreeSet<String>,
    package: &str,
) {
    validate_nonempty(report, "package", package);
    if package != WORKSPACE_OWNER && !workspace_crates.contains(package) {
        report.push(
            DIAGNOSTIC_UNKNOWN_CRATE,
            format!("unknown workspace crate {package}"),
        );
    }
}

fn validate_allowed_classification(report: &mut ValidationReport, classification: &str) {
    validate_nonempty(report, "classification", classification);
    if !classification.is_empty() && !ALLOWED_EDGE_CLASSIFICATIONS.contains(&classification) {
        report.push(
            "unknown-classification",
            format!("unknown dependency classification {classification}"),
        );
    }
}

fn validate_nonempty(report: &mut ValidationReport, label: &'static str, value: &str) {
    if value.trim().is_empty() {
        report.push("missing-field", format!("{label} is empty"));
    }
}

fn validate_unique(report: &mut ValidationReport, label: &'static str, values: &[String]) {
    let mut seen = BTreeSet::new();
    for value in values {
        if !seen.insert(value) {
            report.push("duplicate-field", format!("duplicate {label}: {value}"));
        }
    }
}

fn set_from(values: &[String]) -> BTreeSet<String> {
    values.iter().cloned().collect()
}

fn scoped_packages(rail: &Rail) -> BTreeSet<String> {
    let mut packages = rail
        .selected_packages
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    for donor in &rail.donors {
        packages.insert(donor.package.clone());
    }
    packages
}

fn is_broad_workspace_fallback(command: &str, scoped_packages: &BTreeSet<String>) -> bool {
    if !command.contains("--workspace") {
        return false;
    }
    if command.contains(BROAD_WORKSPACE_ALL_TARGETS) {
        return true;
    }
    !scoped_packages
        .iter()
        .all(|package| command_mentions_package(command, package))
}

fn command_mentions_package(command: &str, package: &str) -> bool {
    let short_flag = format!("{PACKAGE_SHORT_FLAG_PREFIX}{package}");
    let long_flag = format!("{PACKAGE_LONG_FLAG_PREFIX}{package}");
    let package_expr = format!("{PACKAGE_EXPR_PREFIX}{package}{PACKAGE_EXPR_SUFFIX}");
    command.contains(&short_flag) || command.contains(&long_flag) || command.contains(&package_expr)
}

fn has_matching_feature_owner(manifest: &RailManifest, donor: &Donor) -> bool {
    manifest.inventory.feature_owners.iter().any(|owner| {
        owner.package == donor.package
            && owner.dependency == donor.dependency
            && donor
                .features
                .iter()
                .all(|feature| owner.features.contains(feature))
    })
}

fn fixture_matches(case: &FixtureCase, report: &ValidationReport) -> bool {
    if case.should_pass {
        return report.is_success();
    }
    if report.is_success() {
        return false;
    }
    match case.expected_code {
        Some(code) => report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == code),
        None => true,
    }
}

fn self_test_cases() -> Vec<FixtureCase> {
    vec![
        FixtureCase {
            name: "valid-selected-rail-metadata",
            manifest: valid_fixture_manifest(),
            should_pass: true,
            expected_code: None,
        },
        FixtureCase {
            name: "missing-donor-fails-closed",
            manifest: missing_donor_fixture(),
            should_pass: false,
            expected_code: Some(DIAGNOSTIC_MISSING_DONOR),
        },
        FixtureCase {
            name: "unknown-donor-crate-fails-closed",
            manifest: unknown_donor_fixture(),
            should_pass: false,
            expected_code: Some(DIAGNOSTIC_UNKNOWN_CRATE),
        },
        FixtureCase {
            name: "incompatible-target-fails-closed",
            manifest: incompatible_target_fixture(),
            should_pass: false,
            expected_code: Some(DIAGNOSTIC_UNSUPPORTED_TARGET),
        },
        FixtureCase {
            name: "broad-workspace-fallback-fails-closed",
            manifest: broad_workspace_fixture(),
            should_pass: false,
            expected_code: Some(DIAGNOSTIC_BROAD_WORKSPACE),
        },
        FixtureCase {
            name: "missing-patched-polars-policy-fails-closed",
            manifest: missing_patch_policy_fixture(),
            should_pass: false,
            expected_code: Some(DIAGNOSTIC_MISSING_PATCH_POLICY),
        },
    ]
}

fn valid_fixture_manifest() -> RailManifest {
    RailManifest {
        schema_version: "1".to_string(),
        inventory: Inventory {
            workspace_crates: vec![
                "seaglass-pipeline".to_string(),
                "seaglass-cli".to_string(),
                "seaglass-types".to_string(),
            ],
            supported_targets: vec!["x86_64-unknown-linux-gnu".to_string()],
            patched_crates: vec![PatchedCrate {
                crate_name: REQUIRED_PATCHED_CRATE.to_string(),
                path: "patches/polars-io".to_string(),
                classification: "patched-polars-policy".to_string(),
                rationale: "keep wasm-incompatible tokio features out of patched Polars IO".to_string(),
            }],
            reviewed_manifests: vec![ManifestReview {
                path: "seaglass-pipeline/Cargo.toml".to_string(),
                package: "seaglass-pipeline".to_string(),
                dependency: "polars".to_string(),
                features: vec!["lazy".to_string()],
                target_cfgs: vec!["all".to_string()],
                classification: "selected-crate-requirement".to_string(),
                rationale: "selected pipeline rail owns lazy dataframe behavior".to_string(),
            }],
            feature_owners: vec![
                FeatureOwner {
                    package: "seaglass-cli".to_string(),
                    dependency: "tokio".to_string(),
                    features: vec!["full".to_string()],
                    target_cfgs: vec!["not(target_arch = \"wasm32\")".to_string()],
                    classification: "donor-root-requirement".to_string(),
                    rationale: "native CLI donor keeps tokio/full explicit for this rail".to_string(),
                },
                FeatureOwner {
                    package: "seaglass-pipeline".to_string(),
                    dependency: "polars".to_string(),
                    features: vec!["lazy".to_string()],
                    target_cfgs: vec!["all".to_string()],
                    classification: "selected-crate-requirement".to_string(),
                    rationale: "selected crate owns Polars lazy usage".to_string(),
                },
            ],
            known_donor_root_commands: vec![KnownDonorCommand {
                name: "pipeline Octet donor root".to_string(),
                command: "CARGO_INCREMENTAL=0 ./scripts/octet-check.sh --workspace -p seaglass-pipeline -p seaglass-cli -- --lib --bins".to_string(),
                classification: "donor-root-requirement".to_string(),
                evidence: "AGENTS.md".to_string(),
            }],
        },
        rails: vec![valid_fixture_rail()],
    }
}

fn valid_fixture_rail() -> Rail {
    Rail {
        name: "seaglass-pipeline-octet-donor-root".to_string(),
        capability: "testing".to_string(),
        package_expression: "package(seaglass-pipeline) with donor package(seaglass-cli)".to_string(),
        selected_packages: vec!["seaglass-pipeline".to_string()],
        target: "x86_64-unknown-linux-gnu".to_string(),
        target_cfg_assumptions: vec!["not(target_arch = \"wasm32\")".to_string()],
        donors: vec![Donor {
            package: "seaglass-cli".to_string(),
            dependency: "tokio".to_string(),
            features: vec!["full".to_string()],
            classification: "donor-root-requirement".to_string(),
            rationale: "native CLI donor keeps tokio/full explicit".to_string(),
        }],
        command: "CARGO_INCREMENTAL=0 ./scripts/octet-check.sh --workspace -p seaglass-pipeline -p seaglass-cli -- --lib --bins".to_string(),
        command_source: "docs/polars-feature-donor-rails.ncl".to_string(),
        command_scope: "bounded-workspace-packages".to_string(),
        disallowed_broad_fallbacks: vec![BROAD_WORKSPACE_ALL_TARGETS.to_string()],
        patched_crate_policy: "root Cargo.toml patches polars-io; this native rail must not be used as wasm proof".to_string(),
        expected_output_shape: "metadata validation or Tiger Style transcript".to_string(),
        known_blockers: vec![KnownBlocker {
            category: "unrelated-workspace-noise".to_string(),
            signature: "seaglass-cli findings after pipeline slice".to_string(),
            next_best_check: "record as unrelated workspace noise".to_string(),
        }],
        failure_modes: vec![
            FailureMode {
                category: "selected-crate-regression".to_string(),
                diagnostic: "new seaglass-pipeline finding".to_string(),
                evidence_rule: "classify as selected crate only when touched path matches".to_string(),
            },
            FailureMode {
                category: "donor-resolution-failure".to_string(),
                diagnostic: "missing seaglass-cli donor".to_string(),
                evidence_rule: "fix metadata before replay".to_string(),
            },
            FailureMode {
                category: "patched-polars-blocker".to_string(),
                diagnostic: "patched polars-io/tokio mismatch".to_string(),
                evidence_rule: "record as patched Polars blocker".to_string(),
            },
            FailureMode {
                category: "unrelated-workspace-noise".to_string(),
                diagnostic: "other package warning".to_string(),
                evidence_rule: "name next best focused check".to_string(),
            },
        ],
        positive_checks: vec![FixtureCheck {
            id: "valid-metadata".to_string(),
            kind: "positive".to_string(),
            proves: "expected donor set and target are accepted".to_string(),
        }],
        negative_checks: vec![
            FixtureCheck {
                id: REQUIRED_NEGATIVE_MISSING_DONOR.to_string(),
                kind: "negative".to_string(),
                proves: "missing donors fail closed".to_string(),
            },
            FixtureCheck {
                id: REQUIRED_NEGATIVE_UNKNOWN_DONOR.to_string(),
                kind: "negative".to_string(),
                proves: "unknown donors fail closed".to_string(),
            },
            FixtureCheck {
                id: REQUIRED_NEGATIVE_TARGET_MISMATCH.to_string(),
                kind: "negative".to_string(),
                proves: "unsupported targets fail closed".to_string(),
            },
            FixtureCheck {
                id: REQUIRED_NEGATIVE_BROAD_WORKSPACE.to_string(),
                kind: "negative".to_string(),
                proves: "broad workspace fallback fails closed".to_string(),
            },
        ],
    }
}

fn missing_donor_fixture() -> RailManifest {
    let mut manifest = valid_fixture_manifest();
    manifest.rails[0].donors.clear();
    manifest
}

fn unknown_donor_fixture() -> RailManifest {
    let mut manifest = valid_fixture_manifest();
    manifest.rails[0].donors[0].package = "seaglass-unknown".to_string();
    manifest
}

fn incompatible_target_fixture() -> RailManifest {
    let mut manifest = valid_fixture_manifest();
    manifest.rails[0].target = "wasm32-unknown-unknown".to_string();
    manifest
}

fn broad_workspace_fixture() -> RailManifest {
    let mut manifest = valid_fixture_manifest();
    manifest.rails[0].command =
        "CARGO_INCREMENTAL=0 ./scripts/octet-check.sh --workspace -- --all-targets".to_string();
    manifest
}

fn missing_patch_policy_fixture() -> RailManifest {
    let mut manifest = valid_fixture_manifest();
    manifest.inventory.patched_crates.clear();
    manifest.rails[0].patched_crate_policy.clear();
    manifest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_selected_rail_metadata() {
        let manifest = valid_fixture_manifest();
        let report = validate_manifest(&manifest);
        assert!(report.is_success(), "{}", render_validation_report(&report));
        assert_eq!(report.commands.len(), 1);
        assert!(render_commands(&report).contains("seaglass-cli"));
    }

    #[test]
    fn rejects_missing_donor() {
        let report = validate_manifest(&missing_donor_fixture());
        assert_has_code(&report, DIAGNOSTIC_MISSING_DONOR);
    }

    #[test]
    fn rejects_unknown_donor_crate() {
        let report = validate_manifest(&unknown_donor_fixture());
        assert_has_code(&report, DIAGNOSTIC_UNKNOWN_CRATE);
    }

    #[test]
    fn rejects_incompatible_target() {
        let report = validate_manifest(&incompatible_target_fixture());
        assert_has_code(&report, DIAGNOSTIC_UNSUPPORTED_TARGET);
    }

    #[test]
    fn rejects_accidental_broad_workspace_fallback() {
        let report = validate_manifest(&broad_workspace_fixture());
        assert_has_code(&report, DIAGNOSTIC_BROAD_WORKSPACE);
    }

    #[test]
    fn rejects_hidden_patched_polars_policy() {
        let report = validate_manifest(&missing_patch_policy_fixture());
        assert_has_code(&report, DIAGNOSTIC_MISSING_PATCH_POLICY);
    }

    #[test]
    fn self_test_suite_covers_positive_and_negative_fixtures() {
        let report = run_self_tests();
        assert!(report.is_success, "{}", render_self_test_report(&report));
        assert!(report
            .lines
            .iter()
            .any(|line| line.contains("valid-selected-rail")));
        assert!(report
            .lines
            .iter()
            .any(|line| line.contains("missing-donor")));
        assert!(report
            .lines
            .iter()
            .any(|line| line.contains("unknown-donor")));
        assert!(report
            .lines
            .iter()
            .any(|line| line.contains("incompatible-target")));
        assert!(report
            .lines
            .iter()
            .any(|line| line.contains("broad-workspace")));
    }

    fn assert_has_code(report: &ValidationReport, code: &'static str) {
        assert!(!report.is_success(), "negative fixture unexpectedly passed");
        assert!(
            report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == code),
            "expected diagnostic {code}, got {}",
            render_validation_report(report)
        );
    }
}
