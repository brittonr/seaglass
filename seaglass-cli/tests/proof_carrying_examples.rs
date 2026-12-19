#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::underscore_in_module_filename,
        tigerstyle::ambient_clock,
        tigerstyle::ambient_env,
        tigerstyle::unbounded_collection_growth,
        tigerstyle::no_unwrap,
        tigerstyle::no_panic,
        tigerstyle::function_length,
        tigerstyle::excessive_file_length,
        tigerstyle::ambiguous_params,
        tigerstyle::non_trait_imports,
        tigerstyle::assertion_density,
        tigerstyle::platform_dependent_cast,
        reason = "integration-test shell includes the shared CLI test helpers, reads the checked-in generated manifest, invokes the real CLI, and accumulates bounded per-fixture diagnostics; u64 report counts are converted to the native collection index at this host-only test boundary"
    )
)]
//! Manifest-driven proof acceptance for executable examples.

#[path = "helpers/mod.rs"]
mod helpers;
use helpers::*;

use seaglass_content_identity::{fingerprint_canonical_bytes, FingerprintDomain};
use seaglass_runtime_fixtures::proof::{
    classify_fixture_observation, FixtureObservation, ParsedFixtureSpec, RawFixtureSpec,
    ValidationObservation,
};

const GENERATED_MANIFEST: &str = "docs/generated/example-fixture-evidence.json";
const FIXED_EXECUTION_TIMESTAMP: &str = "2026-05-05T00:00:00Z";
const INLINE_INPUT_PREFIX: &str = "inline:";
const INJECT_MISMATCH_ENV: &str = "SEAGLASS_PROOF_INJECT_MISMATCH";
const INJECT_MISMATCH_VALUE: &str = "1";
const INJECTED_NODE: &str = "injected-proof-mismatch";

#[derive(serde::Deserialize)]
struct Manifest {
    schema: String,
    source_manifest: String,
    entries: Vec<RawFixtureSpec>,
}

#[test]
fn every_executable_manifest_entry_produces_accepted_evidence() {
    let root = project_root();
    let manifest_path = root.join(GENERATED_MANIFEST);
    let text = read_text(&manifest_path, "read proof fixture manifest");
    let manifest: Manifest = must_ok(serde_json::from_str(&text), "parse proof fixture manifest");
    assert_eq!(manifest.schema, "seaglass.proof-fixture-manifest.v1");
    assert_eq!(
        manifest.source_manifest,
        "docs/example-fixture-coverage.ncl"
    );
    assert_ne!(manifest.entries.len(), 0);

    let is_injecting_mismatch =
        std::env::var(INJECT_MISMATCH_ENV).is_ok_and(|value| value == INJECT_MISMATCH_VALUE);
    let mut has_injected_mismatch = false;
    let mut seen = std::collections::BTreeSet::new();
    let mut failures = Vec::new();
    for mut raw in manifest.entries {
        if is_injecting_mismatch && !has_injected_mismatch && raw.expected_exit == 0 {
            raw.required_nodes = vec![INJECTED_NODE.to_string()];
            has_injected_mismatch = true;
        }
        if !seen.insert(raw.pipeline_path.clone()) {
            failures.push(format!(
                "duplicate manifest execution case: {}",
                raw.pipeline_path
            ));
            continue;
        }
        if let Err(error) = verify_identities(&root, &raw) {
            failures.push(format!("{}: {error}", raw.pipeline_path));
            continue;
        }
        let spec = match ParsedFixtureSpec::parse(raw) {
            Ok(spec) => spec,
            Err(error) => {
                failures.push(format!("manifest parse failed: {error}"));
                continue;
            }
        };
        match execute_and_observe(&root, &spec, false) {
            Ok(observation) => {
                if let Err(error) = classify_fixture_observation(&spec, &observation) {
                    failures.push(format!(
                        "{}: {error}; diagnostic={:?}",
                        spec.pipeline_path(),
                        observation.diagnostic
                    ));
                }
            }
            Err(error) => failures.push(format!("{}: {error}", spec.pipeline_path())),
        }
    }
    if is_injecting_mismatch && !has_injected_mismatch {
        failures.push("controlled mismatch was not injected".to_string());
    }
    assert_eq!(
        failures.len(),
        0,
        "proof-carrying example execution failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn output_exact_rejects_mutated_public_runner_output() {
    let root = project_root();
    let text = read_text(
        &root.join(GENERATED_MANIFEST),
        "read proof fixture manifest",
    );
    let manifest: Manifest = must_ok(serde_json::from_str(&text), "parse proof fixture manifest");
    let raw = manifest
        .entries
        .into_iter()
        .find(|entry| entry.pipeline_path == "examples/audit-receipts/pipeline.ncl")
        .expect("audit output-exact fixture");
    must_ok(
        verify_identities(&root, &raw),
        "verify audit fixture identities",
    );
    let spec = ParsedFixtureSpec::parse(raw).expect("audit fixture parses");
    let observed = execute_and_observe(&root, &spec, true).expect("run and mutate audit output");
    assert_eq!(observed.exit_code, spec.expected_exit());
    assert_eq!(observed.reached_nodes, spec.required_nodes());
    assert!(matches!(
        classify_fixture_observation(&spec, &observed),
        Err(seaglass_runtime_fixtures::proof::FixtureEvidenceError::OutputMismatch { .. })
    ));
}

fn verify_identities(root: &std::path::Path, raw: &RawFixtureSpec) -> Result<(), String> {
    let pipeline_path = root.join(&raw.pipeline_path);
    let pipeline_bytes = std::fs::read(&pipeline_path)
        .map_err(|error| format!("read pipeline {}: {error}", pipeline_path.display()))?;
    let pipeline_digest = digest_bytes(&pipeline_bytes);
    if pipeline_digest != raw.pipeline_identity {
        return Err(format!(
            "pipeline identity drift: expected {}, actual {}",
            raw.pipeline_identity, pipeline_digest
        ));
    }
    for input in &raw.inputs {
        let actual = if input.path.starts_with(INLINE_INPUT_PREFIX) {
            digest_bytes(format!("{INLINE_INPUT_PREFIX}{pipeline_digest}").as_bytes())
        } else {
            let path = root.join(&input.path);
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("read input {}: {error}", path.display()))?;
            digest_bytes(&bytes)
        };
        if actual != input.digest {
            return Err(format!(
                "input identity drift for {}: expected {}, actual {}",
                input.path, input.digest, actual
            ));
        }
    }
    if let Some(output) = raw.expected_output.as_ref() {
        let path = root.join(&output.path);
        let bytes = std::fs::read(&path)
            .map_err(|error| format!("read expected output {}: {error}", path.display()))?;
        let actual = digest_bytes(&bytes);
        if actual != output.digest {
            return Err(format!(
                "expected output identity drift for {}: expected {}, actual {}",
                output.path, output.digest, actual
            ));
        }
    }
    Ok(())
}

fn digest_bytes(bytes: &[u8]) -> String {
    fingerprint_canonical_bytes(FingerprintDomain::Artifact, bytes).digest
}

fn execute_and_observe(
    root: &std::path::Path,
    spec: &ParsedFixtureSpec,
    mutate_output: bool,
) -> Result<FixtureObservation, String> {
    let tmp_root = root.join(".seaglass-test-tmp/proof-carrying-examples");
    std::fs::create_dir_all(&tmp_root)
        .map_err(|error| format!("create proof output root: {error}"))?;
    let dir = tempfile::Builder::new()
        .prefix("proof-")
        .tempdir_in(&tmp_root)
        .map_err(|error| format!("create proof temp dir: {error}"))?;
    let output = dir.path().join("output.csv");
    let report = dir.path().join("report.json");
    let is_audit_fixture = spec.pipeline_path().starts_with("examples/audit-receipts/");
    let pipeline_arg = if is_audit_fixture {
        std::path::Path::new(spec.pipeline_path())
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .ok_or_else(|| "audit pipeline filename is not UTF-8".to_string())?
    } else {
        spec.pipeline_path()
    };
    let current_dir = if is_audit_fixture {
        let pipeline_source = root.join(spec.pipeline_path());
        let pipeline_target = dir.path().join(pipeline_arg);
        std::fs::copy(&pipeline_source, &pipeline_target)
            .map_err(|error| format!("copy audit pipeline: {error}"))?;
        std::fs::copy(
            root.join("examples/audit-receipts/input.csv"),
            dir.path().join("input.csv"),
        )
        .map_err(|error| format!("copy audit input: {error}"))?;
        dir.path().to_path_buf()
    } else {
        root.to_path_buf()
    };
    let output_arg = if is_audit_fixture {
        "output.csv"
    } else {
        output.utf8_or_abort("proof output path UTF-8")
    };
    let report_arg = if is_audit_fixture {
        "report.json"
    } else {
        report.utf8_or_abort("proof report path UTF-8")
    };
    let mut command = runner();
    command.args([
        "-p",
        pipeline_arg,
        "-o",
        output_arg,
        "--report-json",
        report_arg,
        "--execution-timestamp",
        FIXED_EXECUTION_TIMESTAMP,
    ]);
    if is_audit_fixture {
        command.args(["-i", "input.csv"]);
    }
    let process = command
        .current_dir(current_dir)
        .output_or_abort("run proof-carrying example");
    let exit_code = process.status.code().unwrap_or(1);
    let stderr = String::from_utf8_lossy(&process.stderr).to_string();
    let report_value = if report.is_file() {
        let report_text =
            std::fs::read_to_string(&report).map_err(|error| format!("read report: {error}"))?;
        serde_json::from_str::<serde_json::Value>(&report_text)
            .map_err(|error| format!("parse report: {error}"))?
    } else {
        serde_json::Value::Null
    };
    let reached_nodes: Vec<String> = report_value["node_ids_executed"]
        .as_array()
        .map(|nodes| {
            nodes
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let validation_errors = report_value["validation_errors"].as_u64().unwrap_or(0) as usize;
    let validation_warnings = report_value["validation_warnings"].as_u64().unwrap_or(0) as usize;
    let validations = spec
        .validations()
        .iter()
        .map(|expected| ValidationObservation {
            mode: expected.mode.clone(),
            minimum_count: match expected.mode.as_str() {
                "strict" => validation_errors,
                "warn" => validation_warnings,
                "collect" => validation_errors.saturating_add(validation_warnings),
                "skip" => 0usize,
                _ => 0usize,
            },
        })
        .collect();
    let report_diagnostic = report_value["error"]["message"].as_str().unwrap_or("");
    if mutate_output {
        use std::io::Write;
        std::fs::OpenOptions::new()
            .append(true)
            .open(&output)
            .and_then(|mut file| file.write_all(b"corrupted output\n"))
            .map_err(|error| format!("mutate runner output {}: {error}", output.display()))?;
    }
    let output_digest = if spec.expected_output().is_some() && output.is_file() {
        let bytes = std::fs::read(&output)
            .map_err(|error| format!("read output {}: {error}", output.display()))?;
        Some(digest_bytes(&bytes))
    } else {
        None
    };
    Ok(FixtureObservation {
        exit_code,
        reached_nodes,
        validations,
        output_digest,
        diagnostic: Some(format!("{stderr}\n{report_diagnostic}")),
    })
}

#[test]
fn proof_manifest_mutations_fail_with_stable_classes() {
    let root = project_root();
    let text = read_text(
        &root.join(GENERATED_MANIFEST),
        "read proof fixture manifest",
    );
    let manifest: Manifest = must_ok(serde_json::from_str(&text), "parse proof fixture manifest");
    let first = manifest.entries.first().cloned().expect("entry");

    let mut digest_drift = first.clone();
    digest_drift.pipeline_identity = "0".repeat(64usize);
    assert!(verify_identities(&root, &digest_drift)
        .expect_err("digest drift rejected")
        .contains("pipeline identity drift"));

    let mut absent_node = first.clone();
    absent_node.required_nodes = vec!["definitely-absent-node".to_string()];
    let spec = ParsedFixtureSpec::parse(absent_node).expect("mutated spec parses");
    let observation = FixtureObservation {
        exit_code: spec.expected_exit(),
        reached_nodes: Vec::new(),
        validations: Vec::new(),
        output_digest: None,
        diagnostic: None,
    };
    if spec.expected_exit() == 0 {
        assert!(classify_fixture_observation(&spec, &observation)
            .expect_err("absent node rejected")
            .to_string()
            .contains("required node"));
    }
    let parameterized_raw = manifest
        .entries
        .iter()
        .find(|entry| entry.pipeline_path == "examples/parameterized.ncl")
        .cloned()
        .expect("parameterized fixture entry");
    let parameterized =
        ParsedFixtureSpec::parse(parameterized_raw).expect("parameterized fixture spec parses");
    assert_eq!(parameterized.required_nodes(), ["node_1", "node_2"]);
    let missing_second_node = FixtureObservation {
        exit_code: 0,
        reached_nodes: vec!["node_1".to_string()],
        validations: Vec::new(),
        output_digest: None,
        diagnostic: None,
    };
    assert_eq!(
        classify_fixture_observation(&parameterized, &missing_second_node),
        Err(
            seaglass_runtime_fixtures::proof::FixtureEvidenceError::RequiredNodeMissing(
                "node_2".to_string()
            )
        )
    );

    let validation_raw = manifest
        .entries
        .iter()
        .find(|entry| {
            entry
                .pipeline_path
                .ends_with("validation_modes_example.ncl")
        })
        .cloned()
        .expect("validation modes entry");
    let validation_spec = ParsedFixtureSpec::parse(validation_raw).expect("validation spec");
    let missing_validation = FixtureObservation {
        exit_code: 0,
        reached_nodes: validation_spec.required_nodes().to_vec(),
        validations: Vec::new(),
        output_digest: None,
        diagnostic: None,
    };
    assert!(
        classify_fixture_observation(&validation_spec, &missing_validation)
            .expect_err("successful exit without declared observations must fail")
            .to_string()
            .contains("validation mode")
    );
    let zero_warnings = FixtureObservation {
        exit_code: 0,
        reached_nodes: validation_spec.required_nodes().to_vec(),
        validations: vec![ValidationObservation {
            mode: "warn".to_string(),
            minimum_count: 0,
        }],
        output_digest: None,
        diagnostic: None,
    };
    assert!(matches!(
        classify_fixture_observation(&validation_spec, &zero_warnings),
        Err(seaglass_runtime_fixtures::proof::FixtureEvidenceError::ValidationCountMismatch {
            mode,
            expected_minimum: 1,
            actual: 0
        }) if mode == "warn"
    ));
    let one_warning = FixtureObservation {
        validations: vec![ValidationObservation {
            mode: "warn".to_string(),
            minimum_count: 1,
        }],
        ..zero_warnings
    };
    assert!(classify_fixture_observation(&validation_spec, &one_warning).is_ok());

    let diagnostic_raw = manifest
        .entries
        .iter()
        .find(|entry| entry.pipeline_path.ends_with("bad-pipeline.ncl"))
        .cloned()
        .expect("diagnostic entry");
    let diagnostic_spec = ParsedFixtureSpec::parse(diagnostic_raw).expect("diagnostic spec");
    let wrong_diagnostic = FixtureObservation {
        exit_code: diagnostic_spec.expected_exit(),
        reached_nodes: Vec::new(),
        validations: Vec::new(),
        output_digest: None,
        diagnostic: Some("unrelated failure".to_string()),
    };
    assert!(
        classify_fixture_observation(&diagnostic_spec, &wrong_diagnostic)
            .expect_err("wrong expected diagnostic must fail")
            .to_string()
            .contains("diagnostic mismatch")
    );
}
