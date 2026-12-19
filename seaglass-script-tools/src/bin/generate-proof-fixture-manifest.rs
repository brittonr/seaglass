#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Generate/check proof metadata for every executable example manifest entry.

use seaglass_content_identity::{fingerprint_canonical_bytes, FingerprintDomain};
use seaglass_script_tools::paths;

const GENERAL_FAILURE_EXIT_CODE: u8 = 1u8;
const CHECK_FLAG: &str = "--check";
const WRITE_FLAG: &str = "--write";
const SELF_TEST_FLAG: &str = "--self-test";
const SOURCE_MANIFEST: &str = "docs/example-fixture-coverage.ncl";
const GENERATED_MANIFEST: &str = "docs/generated/example-fixture-evidence.json";
const MANIFEST_SCHEMA: &str = "seaglass.proof-fixture-manifest.v1";
const INLINE_INPUT_PREFIX: &str = "inline:";

const EXECUTABLE_GROUPS: [&str; 4] = [
    "cli-root-examples",
    "cli-example-pipelines",
    "audit-receipt-examples",
    "expected-runtime-failure",
];

#[derive(Clone, Debug, serde::Serialize)]
struct GeneratedManifest {
    schema: String,
    source_manifest: String,
    entries: Vec<GeneratedEntry>,
}

#[derive(Clone, Debug, serde::Serialize)]
struct GeneratedEntry {
    id: String,
    pipeline_path: String,
    oracle: String,
    pipeline_identity: String,
    inputs: Vec<GeneratedInput>,
    expected_exit: i32,
    required_nodes: Vec<String>,
    validations: Vec<GeneratedValidation>,
    expected_output: Option<GeneratedOutput>,
    expected_diagnostic: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize)]
struct GeneratedInput {
    path: String,
    digest: String,
    owners: Vec<String>,
}

#[derive(Clone, Debug, serde::Serialize)]
struct GeneratedOutput {
    path: String,
    digest: String,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
struct GeneratedValidation {
    mode: String,
    minimum_count: usize,
}

#[derive(Debug, serde::Deserialize)]
struct CoverageManifest {
    fixtures: Vec<CoverageFixture>,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct CoverageFixture {
    path: String,
    execution: String,
    oracle_level: String,
    expected_output: Option<String>,
    #[serde(default)]
    validation_expectations: Vec<GeneratedValidation>,
}

#[derive(Debug, serde::Deserialize)]
struct EvaluatedPipeline {
    #[serde(default)]
    io: EvaluatedIo,
    pipeline: Vec<EvaluatedNode>,
}

#[derive(Debug, serde::Deserialize)]
struct EvaluatedNode {
    id: String,
}

#[derive(Debug, Default, serde::Deserialize)]
struct EvaluatedIo {
    #[serde(default)]
    input_files: Vec<String>,
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("proof fixture manifest error: {error}");
            std::process::ExitCode::from(GENERAL_FAILURE_EXIT_CODE)
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == SELF_TEST_FLAG) {
        run_self_tests()?;
        println!("proof fixture manifest generator self-test passed");
        return Ok(());
    }
    let is_check = args.iter().any(|arg| arg == CHECK_FLAG);
    let is_write = args.iter().any(|arg| arg == WRITE_FLAG) || !is_check;
    let root = paths::current_repo_root()?;
    let source_path = root.join(SOURCE_MANIFEST);
    let generated_path = root.join(GENERATED_MANIFEST);
    let coverage: CoverageManifest = seaglass_config_nickel::evaluate_file(&source_path)?;
    let parsed = parse_executable_entries(coverage.fixtures)?;
    let manifest = build_manifest(&root, parsed)?;
    let bytes = serde_json::to_vec_pretty(&manifest)?;

    if is_check {
        let existing = std::fs::read(&generated_path).map_err(|error| {
            format!(
                "read {}: {error}; run generate-proof-fixture-manifest --write",
                generated_path.display()
            )
        })?;
        if existing != bytes {
            return Err(format!(
                "generated manifest drift at {}; regenerate with --write",
                generated_path.display()
            )
            .into());
        }
        println!(
            "proof fixture manifest valid: executable_entries={}",
            manifest.entries.len()
        );
        return Ok(());
    }

    if is_write {
        if let Some(parent) = generated_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&generated_path, bytes)?;
        println!(
            "proof fixture manifest written: {} executable entries -> {}",
            manifest.entries.len(),
            generated_path.display()
        );
    }
    Ok(())
}

fn run_self_tests() -> Result<(), String> {
    let first = r#"{ path = "examples/a.ncl", execution = "cli-root-examples", oracle_level = "runtime-smoke" }"#;
    let second = r#"{ path = "examples/b.ncl", execution = "expected-runtime-failure", oracle_level = "expected-runtime-failure" }"#;
    let valid = format!("{{ fixtures = [{first}, {second}] }}");
    let coverage: CoverageManifest = seaglass_config_nickel::evaluate_str(&valid)
        .map_err(|error| format!("self-test manifest evaluation failed: {error}"))?;
    if parse_executable_entries(coverage.fixtures)?.len() != 2usize {
        return Err("self-test valid manifest count mismatch".to_string());
    }
    let duplicate = format!("{{ fixtures = [{first}, {first}] }}");
    let duplicate_coverage: CoverageManifest = seaglass_config_nickel::evaluate_str(&duplicate)
        .map_err(|error| format!("self-test duplicate evaluation failed: {error}"))?;
    let duplicate_error = parse_executable_entries(duplicate_coverage.fixtures)
        .expect_err("self-test duplicate must fail");
    if !duplicate_error.contains("duplicate executable") {
        return Err(format!("self-test wrong duplicate error: {duplicate_error}"));
    }
    for (invalid, expected) in [
        (r#"{ path = "examples/c.ncl", oracle_level = "runtime-smoke" }"#, "execution"),
        (r#"{ path = "examples/c.ncl", execution = "cli-root-examples", oracle_level = "runtime-smoke", validation_expectations = [{ mode = "warn", minimum_count = 0 }] }"#, "minimum_count"),
        (r#"{ path = "examples/c.ncl", execution = "cli-root-examples", oracle_level = "runtime-smoke", validation_expectations = [{ mode = "other", minimum_count = 1 }] }"#, "mode"),
        (r#"{ path = "examples/c.ncl", execution = "cli-root-examples", oracle_level = "runtime-smoke", validation_expectations = [{ mode = "warn", minimum_count = 1 }, { mode = "warn", minimum_count = 2 }] }"#, "duplicate validation mode"),
        (r#"{ path = "examples/c.ncl", execution = "cli-root-examples", oracle_level = "runtime-smoke", validation_expectations = [{ mode = "warn", minimum_count = 1.5 }] }"#, "expected usize"),
        (r#"{ path = "examples/c.ncl", execution = "cli-root-examples", oracle_level = "runtime-smoke", validation_expectations = [{ mode = "warn" }] }"#, "minimum_count"),
    ] {
        let source = format!("{{ fixtures = [{invalid}] }}");
        let result = seaglass_config_nickel::evaluate_str::<CoverageManifest>(&source)
            .map_err(|error| error.to_string())
            .and_then(|manifest| parse_executable_entries(manifest.fixtures).map(|_| ()));
        let error = result.expect_err("self-test invalid validation must fail");
        if !error.contains(expected) {
            return Err(format!("self-test expected {expected:?}, got {error}"));
        }
    }
    let pipeline = r#"{
        io = {
            input_files = ["data/input.csv", "data/input.parquet"],
            output_file = "output/result.csv",
        },
        metadata = { description = "ignore.json" },
        pipeline = [{ id = "first" }, { id = "second" }],
    }"#;
    let evaluated: EvaluatedPipeline = seaglass_config_nickel::evaluate_str(pipeline)
        .map_err(|error| format!("self-test pipeline evaluation failed: {error}"))?;
    let expected_inputs = ["data/input.csv", "data/input.parquet"];
    if evaluated.io.input_files != expected_inputs {
        return Err(format!(
            "self-test wrong declared inputs: {:?}",
            evaluated.io.input_files
        ));
    }
    let node_ids = required_node_ids(evaluated.pipeline)
        .map_err(|error| format!("self-test node IDs: {error}"))?;
    if node_ids != ["first", "second"] {
        return Err(format!("self-test wrong node IDs: {node_ids:?}"));
    }
    let dynamic = r#"let names = ["name", "address"] in {
        pipeline = std.array.map_with_index
          (fun i _ => { id = "node_%{std.to_string (i + 1)}" })
          names,
    }"#;
    let dynamic_evaluated: EvaluatedPipeline = seaglass_config_nickel::evaluate_str(dynamic)
        .map_err(|error| format!("self-test dynamic node evaluation failed: {error}"))?;
    let dynamic_nodes = required_node_ids(dynamic_evaluated.pipeline)
        .map_err(|error| format!("self-test dynamic node IDs: {error}"))?;
    if dynamic_nodes != ["node_1", "node_2"] {
        return Err(format!("self-test wrong dynamic node IDs: {dynamic_nodes:?}"));
    }
    if required_node_ids(Vec::new()).is_ok() {
        return Err("self-test empty pipeline accepted".to_string());
    }
    let malformed = r#"{ io = { input_files = "data/input.csv" }, pipeline = [{ id = "first" }] }"#;
    if seaglass_config_nickel::evaluate_str::<EvaluatedPipeline>(malformed).is_ok() {
        return Err("self-test malformed input list passed".to_string());
    }
    Ok(())
}

fn parse_executable_entries(
    mut fixtures: Vec<CoverageFixture>,
) -> Result<Vec<CoverageFixture>, String> {
    fixtures.retain(|entry| EXECUTABLE_GROUPS.contains(&entry.execution.as_str()));
    fixtures.sort_by(|left, right| left.path.cmp(&right.path));
    let mut previous = None;
    for item in &fixtures {
        if previous == Some(item.path.as_str()) {
            return Err(format!("duplicate executable manifest entry: {}", item.path));
        }
        previous = Some(&item.path);
        let mut modes = std::collections::BTreeSet::new();
        for validation in &item.validation_expectations {
            if !["strict", "warn", "collect", "skip"].contains(&validation.mode.as_str()) {
                return Err(format!(
                    "{}: unknown validation mode {:?}",
                    item.path, validation.mode
                ));
            }
            if !modes.insert(validation.mode.as_str()) {
                return Err(format!(
                    "{}: duplicate validation mode {:?}",
                    item.path, validation.mode
                ));
            }
            if validation.minimum_count == 0 {
                return Err(format!("{}: minimum_count must be positive", item.path));
            }
        }
    }
    if fixtures.is_empty() {
        return Err("no executable fixture entries found".to_string());
    }
    Ok(fixtures)
}

fn build_manifest(
    root: &std::path::Path,
    parsed: Vec<CoverageFixture>,
) -> Result<GeneratedManifest, Box<dyn std::error::Error>> {
    let mut entries = Vec::with_capacity(parsed.len());
    for item in parsed {
        let pipeline_path = root.join(&item.path);
        let pipeline_bytes = std::fs::read(&pipeline_path)
            .map_err(|error| format!("read {}: {error}", pipeline_path.display()))?;
        let pipeline_identity = digest_bytes(&pipeline_bytes);
        let evaluated: EvaluatedPipeline = seaglass_config_nickel::evaluate_file(&pipeline_path)
            .map_err(|error| format!("evaluate {}: {error}", pipeline_path.display()))?;
        let input_candidates = discover_inputs(root, &pipeline_path, &evaluated.io.input_files)?;
        let required_nodes = required_node_ids(evaluated.pipeline)
            .map_err(|error| format!("{}: {error}", item.path))?;
        let mut inputs = if input_candidates.is_empty() {
            vec![GeneratedInput {
                path: format!("{INLINE_INPUT_PREFIX}{}", item.path),
                digest: digest_bytes(
                    format!("{INLINE_INPUT_PREFIX}{pipeline_identity}").as_bytes(),
                ),
                owners: Vec::new(),
            }]
        } else {
            input_candidates
                .into_iter()
                .map(|(path, digest)| GeneratedInput {
                    path,
                    digest,
                    owners: Vec::new(),
                })
                .collect()
        };
        inputs.sort_by(|left, right| left.path.cmp(&right.path));
        const RUNNER_EXECUTION_FAILURE_EXIT: i32 = 4;
        let expected_exit = if item.oracle_level == "expected-runtime-failure" {
            RUNNER_EXECUTION_FAILURE_EXIT
        } else {
            0
        };
        let expected_output = match (item.oracle_level.as_str(), item.expected_output) {
            ("output-exact", Some(path)) if !path.is_empty() => {
                let golden = root.join(&path);
                let bytes = std::fs::read(&golden)
                    .map_err(|error| format!("read golden output {}: {error}", golden.display()))?;
                Some(GeneratedOutput {
                    path,
                    digest: digest_bytes(&bytes),
                })
            }
            ("output-exact", _) => {
                return Err(format!("{}: output-exact requires expected_output", item.path).into());
            }
            (_, Some(_)) => {
                return Err(format!("{}: expected_output requires output-exact", item.path).into());
            }
            (_, None) => None,
        };
        let expected_diagnostic = expected_diagnostic(&item.path);
        entries.push(GeneratedEntry {
            id: item.path.clone(),
            pipeline_path: item.path,
            oracle: normalize_oracle(&item.oracle_level)?,
            pipeline_identity,
            inputs,
            expected_exit,
            required_nodes,
            validations: item.validation_expectations,
            expected_output,
            expected_diagnostic,
        });
    }

    let mut owners: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    for entry in &entries {
        for input in &entry.inputs {
            owners
                .entry(input.path.clone())
                .or_default()
                .push(entry.id.clone());
        }
    }
    for entry in &mut entries {
        for input in &mut entry.inputs {
            let mut input_owners = owners.get(&input.path).cloned().unwrap_or_default();
            input_owners.sort();
            input_owners.dedup();
            input.owners = input_owners;
        }
    }

    Ok(GeneratedManifest {
        schema: MANIFEST_SCHEMA.to_string(),
        source_manifest: SOURCE_MANIFEST.to_string(),
        entries,
    })
}

fn normalize_oracle(oracle: &str) -> Result<String, Box<dyn std::error::Error>> {
    match oracle {
        "runtime-smoke" | "output-exact" | "expected-runtime-failure" => Ok(oracle.to_string()),
        other => Err(format!("unknown executable oracle {other:?}").into()),
    }
}

fn digest_bytes(bytes: &[u8]) -> String {
    fingerprint_canonical_bytes(FingerprintDomain::Artifact, bytes).digest
}

fn discover_inputs(
    root: &std::path::Path,
    pipeline_path: &std::path::Path,
    declared_paths: &[String],
) -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
    let mut discovered = std::collections::BTreeMap::new();
    for declared_path in declared_paths {
        let candidates = [
            root.join(declared_path),
            pipeline_path.parent().unwrap_or(root).join(declared_path),
        ];
        let existing = candidates
            .into_iter()
            .find(|candidate| candidate.is_file())
            .ok_or_else(|| {
                format!(
                    "declared input {declared_path:?} for {} does not exist",
                    pipeline_path.display()
                )
            })?;
        let relative = existing
            .strip_prefix(root)
            .map_err(|error| format!("{} escapes repository root: {error}", existing.display()))?
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = std::fs::read(&existing)?;
        discovered.insert(relative, digest_bytes(&bytes));
    }
    Ok(discovered.into_iter().collect())
}

fn required_node_ids(nodes: Vec<EvaluatedNode>) -> Result<Vec<String>, String> {
    let mut ids: Vec<_> = nodes.into_iter().map(|node| node.id).collect();
    if ids.is_empty() {
        return Err("evaluated pipeline has no nodes".to_string());
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

fn expected_diagnostic(path: &str) -> Option<String> {
    match path {
        "examples/validation_with_colors.ncl" => Some("RemoveColumn transformation requires parameters".to_string()),
        "examples/audit-receipts/bad-pipeline.ncl" => Some("missing_name".to_string()),
        _ => None,
    }
}
