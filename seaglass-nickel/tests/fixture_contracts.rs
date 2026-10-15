#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Test fixture contract validation.
//!
//! Validates retained negative fixtures, product presets, and configuration
//! contracts so schema drift is caught before runtime.

// Executable fixture contracts preserve the local export behavior and no-fit decisions.
// r[verify nickel-stdlib.nickel-export-reassessment]
// r[verify nickel-stdlib.nickel-export-reassessment.scenario.fit]
// r[verify nickel-stdlib.nickel-export-reassessment.scenario.no-fit]
// r[verify nickel-stdlib.nickel-export-reassessment.scenario.shell]
// r[verify nickel-stdlib.nickel-export-reassessment.scenario.triggered]
// r[verify nickel-stdlib.nickel-export-reassessment.scenario.unchanged]
// r[verify nickel-stdlib.nickel-export-reassessment.scenario.unpublished]
// r[verify nickel-stdlib.shared-nickel-export-core]
// r[verify nickel-stdlib.shared-nickel-export-core.compatibility]
// r[verify nickel-stdlib.shared-nickel-export-core.compatibility.scenario.agree]
// r[verify nickel-stdlib.shared-nickel-export-core.compatibility.scenario.fail-closed]
// r[verify nickel-stdlib.shared-nickel-export-core.compatibility.scenario.non-claim]
// r[verify nickel-stdlib.shared-nickel-export-core.scenario.accurate-map]
// r[verify nickel-stdlib.shared-nickel-export-core.scenario.false-provenance]
// r[verify nickel-stdlib.shared-nickel-export-core.scenario.no-fit]
// r[verify nickel-stdlib.shared-nickel-export-core.source]
// r[verify nickel-stdlib.shared-nickel-export-core.source.scenario.accepted]
// r[verify nickel-stdlib.shared-nickel-export-core.source.scenario.shell-rejected]

use seaglass_nickel::evaluator::{
    evaluate_file, evaluate_mapping_file, evaluate_pipeline_strict_file,
    evaluate_pipeline_strict_str,
};
use serde::Deserialize;
use std::fmt::Display;
use std::path::{Path, PathBuf};

fn must_ok<T, E: Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}


/// Find the project root (contains Cargo.toml workspace).
fn project_root() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dir.pop();
    dir
}

// ---------------------------------------------------------------------------
// Negative fixture manifest and pure parity core
// ---------------------------------------------------------------------------

const NEGATIVE_FIXTURE_MANIFEST: &str = "seaglass-nickel/tests/fixtures/negative/manifest.ncl";
const NEGATIVE_EVALUATOR_PIPELINE: &str = "pipeline";
const NEGATIVE_EVALUATOR_MAPPING: &str = "mapping";
const NEGATIVE_EVALUATOR_NICKEL: &str = "nickel";
const STALE_EXCEPTION_OWNER_MARKERS: &[&str] = &[".cairn/changes/", ".cairn/archive/"];
const DEV_RAIL_CONTROL_PLANE_CATALOG: &str = "docs/dev-rail-control-plane.ncl";
const DEV_RAIL_CONTROL_PLANE_NEGATIVE_FIXTURES: &[&str] = &[
    "docs/fixtures/dev-rail-control-plane/negative/missing-required-evidence.ncl",
    "docs/fixtures/dev-rail-control-plane/negative/invalid-profile.ncl",
];
const NICKEL_EXPORT_ARTIFACT_MANIFEST: &str = "docs/nickel-export-artifacts.ncl";
const NICKEL_EXPORT_ARTIFACT_NEGATIVE_FIXTURES: &[&str] = &[
    "docs/fixtures/nickel-export-artifacts/negative/unsupported-format.ncl",
    "docs/fixtures/nickel-export-artifacts/negative/unsafe-output-path.ncl",
];
const NICKEL_ARTIFACT_CUSTOMS_POLICY: &str = "docs/nickel-artifact-customs.ncl";
const NICKEL_ARTIFACT_CUSTOMS_NEGATIVE_FIXTURES: &[&str] = &[
    "docs/fixtures/nickel-artifact-customs/negative/missing-evidence.ncl",
    "docs/fixtures/nickel-artifact-customs/negative/unsupported-support-label.ncl",
];

const REVIEWED_EXCEPTION_REQUIRED_MARKERS: &[&str] = &[
    "owner_kind=",
    "owner_id=",
    "rationale=",
    "replacement_evidence=",
    "review_gate=",
];
const EMPTY_REPLACEMENT_EVIDENCE_MARKERS: &[&str] =
    &["replacement_evidence=[]", "replacement_evidence = []"];

#[test]
fn dev_rail_control_plane_contract_validates_selected_catalog_and_negatives() {
    let root = project_root();
    let catalog = root.join(DEV_RAIL_CONTROL_PLANE_CATALOG);
    let positive: Result<serde_json::Value, _> = evaluate_file(&catalog);
    assert!(
        positive.is_ok(),
        "dev rail control-plane catalog should validate: {:?}",
        positive.err()
    );

    for fixture in DEV_RAIL_CONTROL_PLANE_NEGATIVE_FIXTURES {
        let path = root.join(fixture);
        let result: Result<serde_json::Value, _> = evaluate_file(&path);
        assert!(
            result.is_err(),
            "negative dev rail control-plane fixture should fail: {}",
            path.display()
        );
    }
}

#[test]
fn nickel_export_artifact_manifest_validates_selected_jobs_and_negatives() {
    let root = project_root();
    let manifest = root.join(NICKEL_EXPORT_ARTIFACT_MANIFEST);
    let positive: Result<serde_json::Value, _> = evaluate_file(&manifest);
    assert!(
        positive.is_ok(),
        "Nickel export artifact manifest should validate: {:?}",
        positive.err()
    );

    for fixture in NICKEL_EXPORT_ARTIFACT_NEGATIVE_FIXTURES {
        let path = root.join(fixture);
        let result: Result<serde_json::Value, _> = evaluate_file(&path);
        assert!(
            result.is_err(),
            "negative Nickel export artifact fixture should fail: {}",
            path.display()
        );
    }
}

#[test]
fn nickel_artifact_customs_policy_validates_candidates_and_negatives() {
    let root = project_root();
    let policy = root.join(NICKEL_ARTIFACT_CUSTOMS_POLICY);
    let positive: Result<serde_json::Value, _> = evaluate_file(&policy);
    assert!(
        positive.is_ok(),
        "Nickel artifact customs policy should validate: {:?}",
        positive.err()
    );

    for fixture in NICKEL_ARTIFACT_CUSTOMS_NEGATIVE_FIXTURES {
        let path = root.join(fixture);
        let result: Result<serde_json::Value, _> = evaluate_file(&path);
        assert!(
            result.is_err(),
            "negative Nickel artifact customs fixture should fail: {}",
            path.display()
        );
    }
}

#[derive(Debug, Deserialize)]
struct NegativeFixtureManifest {
    families: Vec<NegativeFixtureFamily>,
}

#[derive(Debug, Deserialize)]
struct NegativeFixtureFamily {
    name: String,
    contract_family: String,
    positive_cases: Vec<String>,
    negative_cases: Vec<NegativeFixtureCase>,
    reviewed_exception: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NegativeFixtureCase {
    path: String,
    evaluator: String,
    expected_substrings: Vec<String>,
}

#[derive(Debug)]
enum NegativeEvaluationResult {
    ExpectedFailure { message: String },
    UnexpectedPass,
    UnsupportedEvaluator { evaluator: String },
}

fn load_negative_fixture_manifest(root: &Path) -> NegativeFixtureManifest {
    let path = root.join(NEGATIVE_FIXTURE_MANIFEST);
    let context = format!("load negative fixture manifest {}", path.display());
    must_ok(evaluate_file(&path), &context)
}

fn reviewed_exception_failure(family: &NegativeFixtureFamily) -> Option<String> {
    let exception = family.reviewed_exception.as_ref()?;
    let trimmed = exception.trim();
    if trimmed.is_empty() {
        return Some(format!(
            "{} ({}) has an empty reviewed exception",
            family.name, family.contract_family
        ));
    }
    for marker in STALE_EXCEPTION_OWNER_MARKERS {
        if trimmed.contains(marker) {
            return Some(format!(
                "{} ({}) reviewed exception references stale owner marker {marker}: {trimmed}",
                family.name, family.contract_family
            ));
        }
    }
    for marker in REVIEWED_EXCEPTION_REQUIRED_MARKERS {
        if !trimmed.contains(marker) {
            return Some(format!(
                "{} ({}) reviewed exception missing {marker}",
                family.name, family.contract_family
            ));
        }
    }
    for marker in EMPTY_REPLACEMENT_EVIDENCE_MARKERS {
        if trimmed.contains(marker) {
            return Some(format!(
                "{} ({}) reviewed exception has empty replacement evidence",
                family.name, family.contract_family
            ));
        }
    }
    None
}

fn family_has_reviewed_negative_exception(family: &NegativeFixtureFamily) -> bool {
    family.reviewed_exception.is_some() && reviewed_exception_failure(family).is_none()
}

fn fixture_parity_failures(manifest: &NegativeFixtureManifest) -> Vec<String> {
    let mut failures = Vec::with_capacity(manifest.families.len());
    for family in &manifest.families {
        if family.positive_cases.is_empty() {
            failures.push(format!(
                "{} ({}) declares zero positive cases",
                family.name, family.contract_family
            ));
        }
        if let Some(failure) = reviewed_exception_failure(family) {
            failures.push(failure);
        }
        if family.negative_cases.is_empty() && !family_has_reviewed_negative_exception(family) {
            failures.push(format!(
                "{} ({}) declares zero negative cases and no reviewed exception",
                family.name, family.contract_family
            ));
        }
        for fixture in &family.negative_cases {
            if fixture.expected_substrings.is_empty() {
                failures.push(format!(
                    "{} ({}) negative fixture {} declares zero diagnostic substrings",
                    family.name, family.contract_family, fixture.path
                ));
            }
        }
    }
    failures
}

fn total_positive_cases(manifest: &NegativeFixtureManifest) -> usize {
    manifest
        .families
        .iter()
        .map(|family| family.positive_cases.len())
        .sum()
}

fn total_negative_cases(manifest: &NegativeFixtureManifest) -> usize {
    manifest
        .families
        .iter()
        .map(|family| family.negative_cases.len())
        .sum()
}

fn missing_expected_substrings(message: &str, expected_substrings: &[String]) -> Vec<String> {
    expected_substrings
        .iter()
        .filter(|substring| !message.contains(substring.as_str()))
        .cloned()
        .collect()
}

fn format_negative_fixture_failures(
    unexpected_passes: &[String],
    diagnostic_mismatches: &[String],
) -> String {
    let mut sections = Vec::with_capacity(2);
    if !unexpected_passes.is_empty() {
        sections.push(format!(
            "Unexpected negative fixture passes:\n{}",
            unexpected_passes.join("\n")
        ));
    }
    if !diagnostic_mismatches.is_empty() {
        sections.push(format!(
            "Negative fixture diagnostic mismatches:\n{}",
            diagnostic_mismatches.join("\n")
        ));
    }
    sections.join("\n\n")
}

fn evaluate_negative_fixture(
    root: &Path,
    fixture: &NegativeFixtureCase,
) -> NegativeEvaluationResult {
    let path = root.join(&fixture.path);
    let result: Result<serde_json::Value, _> = match fixture.evaluator.as_str() {
        NEGATIVE_EVALUATOR_PIPELINE => evaluate_pipeline_strict_file(&path),
        NEGATIVE_EVALUATOR_MAPPING => evaluate_mapping_file(&path),
        NEGATIVE_EVALUATOR_NICKEL => evaluate_file(&path),
        evaluator => {
            return NegativeEvaluationResult::UnsupportedEvaluator {
                evaluator: evaluator.to_string(),
            };
        }
    };

    match result {
        Ok(_) => NegativeEvaluationResult::UnexpectedPass,
        Err(error) => NegativeEvaluationResult::ExpectedFailure {
            message: error.to_string(),
        },
    }
}

fn sample_family(
    positive_cases: Vec<String>,
    negative_cases: Vec<NegativeFixtureCase>,
    reviewed_exception: Option<String>,
) -> NegativeFixtureFamily {
    NegativeFixtureFamily {
        name: "sample".to_string(),
        contract_family: "SampleContract".to_string(),
        positive_cases,
        negative_cases,
        reviewed_exception,
    }
}

fn sample_case(expected_substrings: Vec<String>) -> NegativeFixtureCase {
    NegativeFixtureCase {
        path: "sample.ncl".to_string(),
        evaluator: NEGATIVE_EVALUATOR_PIPELINE.to_string(),
        expected_substrings,
    }
}

#[test]
fn negative_fixture_manifest_declares_positive_and_negative_parity() {
    let root = project_root();
    let manifest = load_negative_fixture_manifest(&root);
    let failures = fixture_parity_failures(&manifest);

    assert!(
        !manifest.families.is_empty(),
        "negative fixture manifest should declare at least one family"
    );
    assert!(
        total_positive_cases(&manifest) > 0,
        "negative fixture manifest should report positive coverage"
    );
    assert!(
        total_negative_cases(&manifest) > 0,
        "negative fixture manifest should exercise at least one negative fixture"
    );
    assert!(
        failures.is_empty(),
        "Nickel fixture parity failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn fixture_parity_core_rejects_zero_positive_or_negative_cases() {
    let manifest = NegativeFixtureManifest {
        families: vec![sample_family(Vec::new(), Vec::new(), None)],
    };
    let failures = fixture_parity_failures(&manifest);

    assert!(
        failures
            .iter()
            .any(|failure| failure.contains("zero positive cases")),
        "expected zero-positive failure, got {failures:?}"
    );
    assert!(
        failures
            .iter()
            .any(|failure| failure.contains("zero negative cases")),
        "expected zero-negative failure, got {failures:?}"
    );
}

#[test]
fn fixture_parity_core_accepts_reviewed_negative_exception() {
    let manifest = NegativeFixtureManifest {
        families: vec![sample_family(
            vec!["positive fixture".to_string()],
            Vec::new(),
            Some("owner_kind=spec owner_id=r[testing.durable-non-goal] rationale=compatibility replacement_evidence=scripts/check-compatible.sh review_gate=cairn validate".to_string()),
        )],
    };
    let failures = fixture_parity_failures(&manifest);

    assert!(failures.is_empty(), "unexpected failures: {failures:?}");
}

#[test]
fn fixture_parity_core_rejects_stale_exception_owner() {
    let manifest = NegativeFixtureManifest {
        families: vec![sample_family(
            vec!["positive fixture".to_string()],
            Vec::new(),
            Some("owner_kind=change owner_id=.cairn/changes/archived-owner rationale=waiting replacement_evidence=scripts/check.sh review_gate=cairn validate".to_string()),
        )],
    };
    let failures = fixture_parity_failures(&manifest);

    assert!(
        failures
            .iter()
            .any(|failure| failure.contains("stale owner marker")),
        "expected stale-owner failure, got {failures:?}"
    );
}

#[test]
fn fixture_parity_core_rejects_empty_replacement_evidence() {
    let manifest = NegativeFixtureManifest {
        families: vec![sample_family(
            vec!["positive fixture".to_string()],
            Vec::new(),
            Some("owner_kind=spec owner_id=r[testing.durable-non-goal] rationale=compatibility replacement_evidence=[] review_gate=cairn validate".to_string()),
        )],
    };
    let failures = fixture_parity_failures(&manifest);

    assert!(
        failures
            .iter()
            .any(|failure| failure.contains("empty replacement evidence")),
        "expected empty replacement evidence failure, got {failures:?}"
    );
}

#[test]
fn fixture_parity_core_rejects_empty_diagnostic_expectations() {
    let manifest = NegativeFixtureManifest {
        families: vec![sample_family(
            vec!["positive fixture".to_string()],
            vec![sample_case(Vec::new())],
            None,
        )],
    };
    let failures = fixture_parity_failures(&manifest);

    assert!(
        failures
            .iter()
            .any(|failure| failure.contains("zero diagnostic substrings")),
        "expected empty-diagnostic failure, got {failures:?}"
    );
}

#[test]
fn negative_fixture_failure_summary_separates_failure_classes() {
    let summary = format_negative_fixture_failures(
        &["bad-pipeline.ncl unexpectedly passed".to_string()],
        &["bad-mapping.ncl missing expected substring".to_string()],
    );

    assert!(summary.contains("Unexpected negative fixture passes"));
    assert!(summary.contains("Negative fixture diagnostic mismatches"));
}

#[test]
fn negative_nickel_fixtures_fail_with_expected_diagnostics() {
    let root = project_root();
    let manifest = load_negative_fixture_manifest(&root);
    let mut unexpected_passes = Vec::with_capacity(total_negative_cases(&manifest));
    let mut diagnostic_mismatches = Vec::with_capacity(total_negative_cases(&manifest));

    for family in &manifest.families {
        for fixture in &family.negative_cases {
            match evaluate_negative_fixture(&root, fixture) {
                NegativeEvaluationResult::UnexpectedPass => unexpected_passes.push(format!(
                    "{} [{}] unexpectedly passed",
                    fixture.path, family.contract_family
                )),
                NegativeEvaluationResult::UnsupportedEvaluator { evaluator } => {
                    diagnostic_mismatches.push(format!(
                        "{} [{}] uses unknown evaluator {evaluator}",
                        fixture.path, family.contract_family
                    ));
                }
                NegativeEvaluationResult::ExpectedFailure { message } => {
                    let missing =
                        missing_expected_substrings(&message, &fixture.expected_substrings);
                    if !missing.is_empty() {
                        diagnostic_mismatches.push(format!(
                            "{} [{}] missing substrings {:?}; diagnostic: {}",
                            fixture.path, family.contract_family, missing, message
                        ));
                    }
                }
            }
        }
    }

    let failure_summary =
        format_negative_fixture_failures(&unexpected_passes, &diagnostic_mismatches);
    assert!(
        failure_summary.is_empty(),
        "Negative Nickel fixture failures:\n{failure_summary}"
    );
}

// ---------------------------------------------------------------------------
// Preset instantiation
// ---------------------------------------------------------------------------

#[test]
fn preset_data_cleaning_instantiation_passes_contract() {
    let source = r#"
        let preset = (import "presets/data_cleaning.ncl") & {
            columns = ["name", "email", "phone"],
        } in
        {
            version = preset.version,
            metadata = preset.metadata,
            io = preset.io,
            pipeline = preset.pipeline,
        }
    "#;
    let result: Result<serde_json::Value, _> = evaluate_pipeline_strict_str(source);
    assert!(result.is_ok(), "data_cleaning preset: {:?}", result.err());
}

#[test]
fn preset_csv_to_parquet_instantiation_passes_contract() {
    let source = r#"
        let preset = (import "presets/csv_to_parquet.ncl") & {
            src_file = "data.csv",
            dst_file = "data.parquet",
        } in
        {
            version = preset.version,
            metadata = preset.metadata,
            io = preset.io,
            execution = preset.execution,
            pipeline = preset.pipeline,
        }
    "#;
    let result: Result<serde_json::Value, _> = evaluate_pipeline_strict_str(source);
    assert!(result.is_ok(), "csv_to_parquet preset: {:?}", result.err());
}

#[test]
fn preset_field_mapping_instantiation_passes_contract() {
    let source = r#"
        let preset = (import "presets/field_mapping.ncl") & {
            mappings = [
                { from = "fname", to = "first_name" },
                { from = "lname", to = "last_name" },
            ],
        } in
        {
            version = preset.version,
            metadata = preset.metadata,
            io = preset.io,
            pipeline = preset.pipeline,
        }
    "#;
    let result: Result<serde_json::Value, _> = evaluate_pipeline_strict_str(source);
    assert!(result.is_ok(), "field_mapping preset: {:?}", result.err());
}
