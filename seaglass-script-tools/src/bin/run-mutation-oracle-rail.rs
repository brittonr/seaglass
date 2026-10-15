#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Bounded cargo-mutants driver for SQL oracle validity evidence.

use seaglass_script_tools::paths;

const GENERAL_FAILURE_EXIT_CODE: u8 = 1u8;
const POLICY_PATH: &str = "docs/generated/mutation-oracle-policy.json";
const POLICY_SCHEMA: &str = "seaglass.mutation-oracle-policy.v1";
const TRIAGE_SCHEMA: &str = "seaglass.mutation-oracle-triage.v1";
const RECEIPT_SCHEMA: &str = "seaglass.mutation-oracle-receipt.v1";
const CAMPAIGN_DIR: &str = "target/mutation-oracle/campaign";
const OUTCOMES_RELPATH: &str = "mutants.out/outcomes.json";
const LIST_JSON_FLAG: &str = "--json";
const CHECK_POLICY_FLAG: &str = "--check-policy";
const SELF_TEST_FLAG: &str = "--self-test";
const RUN_FLAG: &str = "--run";
const RECONCILE_EXISTING_FLAG: &str = "--reconcile-existing";
const SUPPLEMENTAL_OUTCOMES_FLAG: &str = "--supplemental-outcomes";
const VALIDATE_RECEIPT_FLAG: &str = "--validate-receipt";
const RECEIPT_FLAG: &str = "--receipt";
const MAX_ALLOWED_MUTANTS: usize = 64usize;
const MAX_ALLOWED_JOBS: usize = 4usize;
const REQUIRED_SCOPE_CLASSES: [&str; 3] = [
    "comparison-and-numeric-tolerance",
    "planner-normalization",
    "query-executor",
];
const RECEIPT_REQUIRED_FIELDS: [&str; 10] = [
    "schema",
    "policy_schema",
    "scope",
    "budget",
    "selected_mutants",
    "killed_count",
    "surviving_count",
    "crash_count",
    "outcomes",
    "triage",
];

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
struct Policy {
    schema: String,
    cargo_mutants_version: String,
    package: String,
    scope: Vec<ScopeEntry>,
    examine_regex: String,
    test_tool: String,
    test_args: Vec<String>,
    budget: Budget,
    acceptance: Acceptance,
    triage_manifest: String,
    receipt_path: String,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
struct ScopeEntry {
    path: String,
    semantic_class: String,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
struct Budget {
    maximum_mutants: usize,
    total_seconds: u64,
    per_mutant_seconds: u64,
    jobs: usize,
    build_jobs: usize,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
struct Acceptance {
    semantic_mutants_must_be_killed: bool,
    survivors_require_triage: bool,
    crashes_are_distinct: bool,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct MutantListEntry {
    name: String,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct CargoOutcomes {
    outcomes: Vec<CargoOutcome>,
    total_mutants: usize,
    caught: usize,
    missed: usize,
    timeout: usize,
    unviable: usize,
    cargo_mutants_version: String,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct CargoOutcome {
    scenario: serde_json::Value,
    summary: String,
    phase_results: Vec<PhaseResult>,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct PhaseResult {
    phase: String,
    #[serde(default)]
    duration: f64,
    process_status: serde_json::Value,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
struct TriageManifest {
    schema: String,
    entries: Vec<TriageEntry>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
struct TriageEntry {
    mutant: String,
    classification: String,
    justification: String,
    owner: String,
    follow_up: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum OutcomeClass {
    Killed,
    Survived,
    Crash,
    Unviable,
}

#[derive(Clone, Debug, serde::Serialize)]
struct ReceiptOutcome {
    mutant: String,
    class: OutcomeClass,
    summary: String,
    phase: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize)]
struct Receipt {
    schema: String,
    policy_schema: String,
    cargo_mutants_version: String,
    scope: Vec<ScopeEntry>,
    budget: Budget,
    selected_mutants: usize,
    killed_count: usize,
    surviving_count: usize,
    crash_count: usize,
    unviable_count: usize,
    outcomes: Vec<ReceiptOutcome>,
    triage: Vec<TriageEntry>,
    accepted: bool,
    elapsed_seconds: u64,
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mutation oracle rail error: {error}");
            std::process::ExitCode::from(GENERAL_FAILURE_EXIT_CODE)
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == SELF_TEST_FLAG) {
        self_test()?;
        println!("mutation oracle rail self-test passed");
        return Ok(());
    }
    let root = paths::current_repo_root()?;
    let policy = load_policy(&root)?;
    validate_policy(&root, &policy)?;
    if args.iter().any(|arg| arg == CHECK_POLICY_FLAG) {
        println!(
            "mutation oracle policy valid: scope={} maximum_mutants={} total_seconds={}",
            policy.scope.len(),
            policy.budget.maximum_mutants,
            policy.budget.total_seconds
        );
        return Ok(());
    }
    if let Some(index) = args.iter().position(|arg| arg == VALIDATE_RECEIPT_FLAG) {
        let receipt_path = args
            .get(index + 1usize)
            .ok_or("--validate-receipt requires PATH")?;
        let text = std::fs::read_to_string(receipt_path)?;
        validate_receipt(&text)?;
        println!("mutation oracle receipt valid: {receipt_path}");
        return Ok(());
    }
    if args.iter().any(|arg| arg == RUN_FLAG) {
        let receipt_path = value_after(&args, RECEIPT_FLAG)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join(&policy.receipt_path));
        run_campaign(&root, &policy, &receipt_path)?;
        return Ok(());
    }
    if args.iter().any(|arg| arg == RECONCILE_EXISTING_FLAG) {
        let receipt_path = value_after(&args, RECEIPT_FLAG)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join(&policy.receipt_path));
        let supplemental =
            value_after(&args, SUPPLEMENTAL_OUTCOMES_FLAG).map(std::path::PathBuf::from);
        reconcile_existing_campaign(&root, &policy, &receipt_path, supplemental.as_deref())?;
        return Ok(());
    }
    Err(
        "use --check-policy, --self-test, --run, --reconcile-existing, or --validate-receipt PATH"
            .into(),
    )
}

fn value_after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let index = args.iter().position(|arg| arg == flag)?;
    args.get(index + 1usize).map(String::as_str)
}

fn load_policy(root: &std::path::Path) -> Result<Policy, Box<dyn std::error::Error>> {
    let path = root.join(POLICY_PATH);
    let text = std::fs::read_to_string(&path)?;
    serde_json::from_str(&text).map_err(|error| format!("parse {}: {error}", path.display()).into())
}

fn validate_policy(root: &std::path::Path, policy: &Policy) -> Result<(), String> {
    if policy.schema != POLICY_SCHEMA {
        return Err(format!("policy schema must be {POLICY_SCHEMA}"));
    }
    if policy.package.is_empty() {
        return Err("policy package is empty".to_string());
    }
    if policy.scope.is_empty() {
        return Err("policy scope is empty".to_string());
    }
    let mut classes = std::collections::BTreeSet::new();
    let mut paths_seen = std::collections::BTreeSet::new();
    for scope in &policy.scope {
        if !root.join(&scope.path).is_file() {
            return Err(format!("scope path is missing: {}", scope.path));
        }
        if !paths_seen.insert(scope.path.as_str()) {
            return Err(format!("duplicate scope path: {}", scope.path));
        }
        classes.insert(scope.semantic_class.as_str());
    }
    for required in REQUIRED_SCOPE_CLASSES {
        if !classes.contains(required) {
            return Err(format!("scope missing semantic class {required}"));
        }
    }
    if policy.examine_regex.is_empty() {
        return Err("policy examine_regex is empty".to_string());
    }
    if policy.test_tool != "nextest" {
        return Err("policy test_tool must be nextest".to_string());
    }
    if policy.test_args.is_empty() {
        return Err("policy test_args are empty".to_string());
    }
    if !(1usize..=MAX_ALLOWED_MUTANTS).contains(&policy.budget.maximum_mutants) {
        return Err("mutation budget maximum_mutants is invalid".to_string());
    }
    if policy.budget.total_seconds == 0u64 || policy.budget.per_mutant_seconds == 0u64 {
        return Err("mutation time budget must be non-zero".to_string());
    }
    if !(1usize..=MAX_ALLOWED_JOBS).contains(&policy.budget.jobs)
        || !(1usize..=MAX_ALLOWED_JOBS).contains(&policy.budget.build_jobs)
    {
        return Err("mutation concurrency budget is invalid".to_string());
    }
    if !policy.acceptance.semantic_mutants_must_be_killed
        || !policy.acceptance.survivors_require_triage
        || !policy.acceptance.crashes_are_distinct
    {
        return Err("mutation acceptance policy must fail closed".to_string());
    }
    Ok(())
}

fn run_campaign(
    root: &std::path::Path,
    policy: &Policy,
    receipt_path: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let selected = list_mutants(root, policy)?;
    if selected.len() != policy.budget.maximum_mutants {
        return Err(format!(
            "selected mutant count {} does not equal declared budget {}",
            selected.len(),
            policy.budget.maximum_mutants
        )
        .into());
    }
    for scope in &policy.scope {
        if !selected
            .iter()
            .any(|mutant| mutant.name.contains(&scope.path))
        {
            return Err(format!("campaign omitted declared scope {}", scope.path).into());
        }
    }

    let campaign_dir = root.join(CAMPAIGN_DIR);
    if campaign_dir.exists() {
        std::fs::remove_dir_all(&campaign_dir)?;
    }
    if let Some(parent) = campaign_dir.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let start = std::time::Instant::now();
    let status = campaign_command(root, policy, &campaign_dir).status()?;
    let elapsed_seconds = start.elapsed().as_secs();
    if elapsed_seconds > policy.budget.total_seconds {
        return Err(format!(
            "campaign exceeded total_seconds budget: {elapsed_seconds} > {}",
            policy.budget.total_seconds
        )
        .into());
    }
    let outcomes_path = campaign_dir.join(OUTCOMES_RELPATH);
    if !status.success() && !outcomes_path.is_file() {
        return Err(
            format!("cargo mutants exited with status {status} before writing outcomes").into(),
        );
    }
    let outcomes_text = std::fs::read_to_string(&outcomes_path)?;
    let cargo_outcomes: CargoOutcomes = serde_json::from_str(&outcomes_text)?;
    if cargo_outcomes.total_mutants != selected.len() {
        return Err(format!(
            "outcomes mutant count {} != selected {}",
            cargo_outcomes.total_mutants,
            selected.len()
        )
        .into());
    }
    let triage = load_triage(root, &policy.triage_manifest)?;
    let receipt = build_receipt(
        policy,
        cargo_outcomes,
        triage,
        selected.len(),
        elapsed_seconds,
    )?;
    let receipt_json = serde_json::to_string_pretty(&receipt)?;
    validate_receipt(&receipt_json)?;
    if let Some(parent) = receipt_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(receipt_path, &receipt_json)?;
    println!(
        "mutation oracle campaign complete: selected={} killed={} survived={} crash={} unviable={} accepted={} receipt={}",
        receipt.selected_mutants,
        receipt.killed_count,
        receipt.surviving_count,
        receipt.crash_count,
        receipt.unviable_count,
        receipt.accepted,
        receipt_path.display()
    );
    if !receipt.accepted {
        return Err("mutation campaign receipt is complete but acceptance failed".into());
    }
    Ok(())
}

fn list_mutants(
    root: &std::path::Path,
    policy: &Policy,
) -> Result<Vec<MutantListEntry>, Box<dyn std::error::Error>> {
    let mut command = base_command(root, policy);
    command.arg("--list").arg(LIST_JSON_FLAG);
    let output = command.output()?;
    if !output.status.success() {
        return Err(format!(
            "cargo mutants --list failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("parse cargo mutants --list JSON: {error}").into())
}

fn campaign_command(
    root: &std::path::Path,
    policy: &Policy,
    campaign_dir: &std::path::Path,
) -> std::process::Command {
    let mut command = base_command(root, policy);
    command
        .arg("--baseline")
        .arg("run")
        .arg("--output")
        .arg(campaign_dir)
        .arg("--")
        .args(&policy.test_args);
    command
}

fn base_command(root: &std::path::Path, policy: &Policy) -> std::process::Command {
    let mut command = std::process::Command::new("cargo");
    command
        .current_dir(root)
        .env("RUSTC_WRAPPER", "")
        .env("CARGO_BUILD_JOBS", policy.budget.build_jobs.to_string())
        .arg("mutants")
        .arg("--package")
        .arg(&policy.package)
        .arg("--no-config")
        .arg("--test-tool")
        .arg(&policy.test_tool)
        .arg("--jobs")
        .arg(policy.budget.jobs.to_string())
        .arg("--timeout")
        .arg(policy.budget.per_mutant_seconds.to_string())
        .arg("--re")
        .arg(&policy.examine_regex);
    for scope in &policy.scope {
        command.arg("--file").arg(&scope.path);
    }
    command
}

fn reconcile_existing_campaign(
    root: &std::path::Path,
    policy: &Policy,
    receipt_path: &std::path::Path,
    supplemental_path: Option<&std::path::Path>,
) -> Result<(), Box<dyn std::error::Error>> {
    let selected = list_mutants(root, policy)?;
    if selected.len() != policy.budget.maximum_mutants {
        return Err(format!(
            "selected mutant count {} does not equal declared budget {}",
            selected.len(),
            policy.budget.maximum_mutants
        )
        .into());
    }
    let outcomes_path = root.join(CAMPAIGN_DIR).join(OUTCOMES_RELPATH);
    let outcomes_text = std::fs::read_to_string(&outcomes_path)?;
    let mut cargo_outcomes: CargoOutcomes = serde_json::from_str(&outcomes_text)?;
    let mut elapsed_seconds = outcome_duration_seconds(&cargo_outcomes);
    if let Some(path) = supplemental_path {
        let supplemental_text = std::fs::read_to_string(path)?;
        let supplemental: CargoOutcomes = serde_json::from_str(&supplemental_text)?;
        elapsed_seconds = elapsed_seconds.saturating_add(outcome_duration_seconds(&supplemental));
        merge_supplemental_outcomes(&mut cargo_outcomes, supplemental)?;
    }
    if elapsed_seconds > policy.budget.total_seconds {
        return Err(format!(
            "recorded campaign exceeded total_seconds budget: {elapsed_seconds} > {}",
            policy.budget.total_seconds
        )
        .into());
    }
    let triage = load_triage(root, &policy.triage_manifest)?;
    let receipt = build_receipt(
        policy,
        cargo_outcomes,
        triage,
        selected.len(),
        elapsed_seconds,
    )?;
    let receipt_json = serde_json::to_string_pretty(&receipt)?;
    validate_receipt(&receipt_json)?;
    if let Some(parent) = receipt_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(receipt_path, receipt_json)?;
    println!(
        "mutation oracle existing campaign reconciled: killed={} survived={} crash={} unviable={} accepted={}",
        receipt.killed_count,
        receipt.surviving_count,
        receipt.crash_count,
        receipt.unviable_count,
        receipt.accepted
    );
    if !receipt.accepted {
        return Err("mutation campaign receipt is complete but acceptance failed".into());
    }
    Ok(())
}

fn outcome_duration_seconds(outcomes: &CargoOutcomes) -> u64 {
    outcomes
        .outcomes
        .iter()
        .flat_map(|outcome| outcome.phase_results.iter())
        .map(|phase| phase.duration)
        .sum::<f64>()
        .ceil() as u64
}

fn merge_supplemental_outcomes(
    primary: &mut CargoOutcomes,
    supplemental: CargoOutcomes,
) -> Result<(), String> {
    for replacement in supplemental.outcomes {
        let Some(replacement_name) = mutant_name(&replacement.scenario) else {
            continue;
        };
        let target = primary
            .outcomes
            .iter_mut()
            .find(|outcome| {
                mutant_name(&outcome.scenario).as_deref() == Some(replacement_name.as_str())
            })
            .ok_or_else(|| {
                format!("supplemental outcome does not match primary mutant: {replacement_name}")
            })?;
        *target = replacement;
    }
    let mutant_outcomes: Vec<&CargoOutcome> = primary
        .outcomes
        .iter()
        .filter(|outcome| mutant_name(&outcome.scenario).is_some())
        .collect();
    primary.total_mutants = mutant_outcomes.len();
    primary.caught = mutant_outcomes
        .iter()
        .filter(|outcome| outcome.summary == "CaughtMutant")
        .count();
    primary.missed = mutant_outcomes
        .iter()
        .filter(|outcome| outcome.summary == "MissedMutant")
        .count();
    primary.timeout = mutant_outcomes
        .iter()
        .filter(|outcome| outcome.summary == "Timeout")
        .count();
    primary.unviable = mutant_outcomes
        .iter()
        .filter(|outcome| outcome.summary == "Unviable")
        .count();
    Ok(())
}

fn load_triage(
    root: &std::path::Path,
    path: &str,
) -> Result<TriageManifest, Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(root.join(path))?;
    let triage: TriageManifest = serde_json::from_str(&text)?;
    if triage.schema != TRIAGE_SCHEMA {
        return Err(format!("triage schema must be {TRIAGE_SCHEMA}").into());
    }
    Ok(triage)
}

fn build_receipt(
    policy: &Policy,
    outcomes: CargoOutcomes,
    triage: TriageManifest,
    selected_mutants: usize,
    elapsed_seconds: u64,
) -> Result<Receipt, String> {
    let mut receipt_outcomes = Vec::new();
    for outcome in outcomes.outcomes {
        let Some(mutant) = mutant_name(&outcome.scenario) else {
            continue;
        };
        let class = classify_outcome(&outcome);
        receipt_outcomes.push(ReceiptOutcome {
            mutant,
            class,
            summary: outcome.summary,
            phase: outcome
                .phase_results
                .last()
                .map(|phase| phase.phase.clone()),
        });
    }
    receipt_outcomes.sort_by(|left, right| left.mutant.cmp(&right.mutant));
    let killed_count = receipt_outcomes
        .iter()
        .filter(|o| o.class == OutcomeClass::Killed)
        .count();
    let surviving_count = receipt_outcomes
        .iter()
        .filter(|o| o.class == OutcomeClass::Survived)
        .count();
    let crash_count = receipt_outcomes
        .iter()
        .filter(|o| o.class == OutcomeClass::Crash)
        .count();
    let unviable_count = receipt_outcomes
        .iter()
        .filter(|o| o.class == OutcomeClass::Unviable)
        .count();
    if killed_count != outcomes.caught.saturating_sub(crash_count)
        || surviving_count != outcomes.missed
        || crash_count < outcomes.timeout
        || unviable_count != outcomes.unviable
    {
        return Err(
            "classified outcome counts do not reconcile with cargo-mutants summary".to_string(),
        );
    }
    reconcile_triage(&receipt_outcomes, &triage.entries)?;
    let has_coverage_gap = triage
        .entries
        .iter()
        .any(|entry| entry.classification == "coverage-gap");
    let accepted = !has_coverage_gap && crash_count == 0usize && unviable_count == 0usize;
    Ok(Receipt {
        schema: RECEIPT_SCHEMA.to_string(),
        policy_schema: policy.schema.clone(),
        cargo_mutants_version: outcomes.cargo_mutants_version,
        scope: policy.scope.clone(),
        budget: policy.budget.clone(),
        selected_mutants,
        killed_count,
        surviving_count,
        crash_count,
        unviable_count,
        outcomes: receipt_outcomes,
        triage: triage.entries,
        accepted,
        elapsed_seconds,
    })
}

fn mutant_name(scenario: &serde_json::Value) -> Option<String> {
    scenario
        .get("Mutant")?
        .get("name")?
        .as_str()
        .map(str::to_string)
}

fn classify_outcome(outcome: &CargoOutcome) -> OutcomeClass {
    if outcome.summary == "Timeout" || outcome.phase_results.iter().any(phase_crashed) {
        return OutcomeClass::Crash;
    }
    match outcome.summary.as_str() {
        "CaughtMutant" => OutcomeClass::Killed,
        "MissedMutant" => OutcomeClass::Survived,
        "Unviable" => OutcomeClass::Unviable,
        _ => OutcomeClass::Crash,
    }
}

fn phase_crashed(phase: &PhaseResult) -> bool {
    let _ = &phase.phase;
    phase.process_status.get("Signalled").is_some() || phase.process_status.get("Signal").is_some()
}

fn reconcile_triage(outcomes: &[ReceiptOutcome], triage: &[TriageEntry]) -> Result<(), String> {
    let survivor_names: std::collections::BTreeSet<&str> = outcomes
        .iter()
        .filter(|outcome| outcome.class == OutcomeClass::Survived)
        .map(|outcome| outcome.mutant.as_str())
        .collect();
    for survivor in &survivor_names {
        let entry = triage
            .iter()
            .find(|entry| entry.mutant == *survivor)
            .ok_or_else(|| format!("untriaged surviving mutant: {survivor}"))?;
        if entry.justification.trim().is_empty() || entry.owner.trim().is_empty() {
            return Err(format!("survivor triage is incomplete: {survivor}"));
        }
        match entry.classification.as_str() {
            "behavior-preserving" => {}
            "coverage-gap" => {
                if entry.follow_up.as_deref().unwrap_or("").trim().is_empty() {
                    return Err(format!("coverage-gap survivor lacks follow_up: {survivor}"));
                }
            }
            other => {
                return Err(format!(
                    "unknown survivor classification {other:?}: {survivor}"
                ))
            }
        }
    }
    for entry in triage {
        if !survivor_names.contains(entry.mutant.as_str()) {
            return Err(format!(
                "triage entry does not match a survivor: {}",
                entry.mutant
            ));
        }
    }
    Ok(())
}

fn validate_receipt(text: &str) -> Result<(), String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| format!("malformed receipt JSON: {error}"))?;
    let object = value
        .as_object()
        .ok_or_else(|| "receipt top level must be an object".to_string())?;
    for field in RECEIPT_REQUIRED_FIELDS {
        if !object.contains_key(field) {
            return Err(format!("receipt missing required field '{field}'"));
        }
    }
    if object.get("schema").and_then(serde_json::Value::as_str) != Some(RECEIPT_SCHEMA) {
        return Err(format!("receipt schema must be {RECEIPT_SCHEMA}"));
    }
    Ok(())
}

fn self_test() -> Result<(), String> {
    let root = paths::current_repo_root().map_err(|error| error.to_string())?;
    let mut policy = load_policy(&root).map_err(|error| error.to_string())?;
    validate_policy(&root, &policy)?;
    policy.budget.maximum_mutants = 0usize;
    if !validate_policy(&root, &policy)
        .expect_err("zero mutant budget must fail")
        .contains("maximum_mutants")
    {
        return Err("policy negative self-test returned wrong error".to_string());
    }

    let killed = synthetic_outcome("killed", "CaughtMutant", serde_json::json!("Success"));
    let survived = synthetic_outcome("survived", "MissedMutant", serde_json::json!("Success"));
    let crash = synthetic_outcome("crash", "CaughtMutant", serde_json::json!({"Signalled": 9}));
    if classify_outcome(&killed) != OutcomeClass::Killed
        || classify_outcome(&survived) != OutcomeClass::Survived
        || classify_outcome(&crash) != OutcomeClass::Crash
    {
        return Err("outcome class self-test failed".to_string());
    }

    let survivor_receipt = ReceiptOutcome {
        mutant: "survived".to_string(),
        class: OutcomeClass::Survived,
        summary: "MissedMutant".to_string(),
        phase: Some("Test".to_string()),
    };
    let justified = TriageEntry {
        mutant: "survived".to_string(),
        classification: "behavior-preserving".to_string(),
        justification: "equivalent branch".to_string(),
        owner: "sql-oracle".to_string(),
        follow_up: None,
    };
    reconcile_triage(
        std::slice::from_ref(&survivor_receipt),
        std::slice::from_ref(&justified),
    )?;
    println!("triage fixture behavior-preserving: PASS");
    let gap = TriageEntry {
        classification: "coverage-gap".to_string(),
        follow_up: Some("testing.sql-follow-up".to_string()),
        ..justified
    };
    reconcile_triage(std::slice::from_ref(&survivor_receipt), &[gap])?;
    println!("triage fixture owned coverage-gap: PASS");
    let untriaged = reconcile_triage(std::slice::from_ref(&survivor_receipt), &[])
        .expect_err("untriaged survivor must fail");
    if !untriaged.contains("untriaged surviving mutant") {
        return Err("untriaged survivor self-test returned wrong error".to_string());
    }
    println!("triage fixture untriaged survivor rejected: PASS");
    let incomplete_receipt = serde_json::json!({"schema": RECEIPT_SCHEMA});
    let receipt_error = validate_receipt(&incomplete_receipt.to_string())
        .expect_err("incomplete receipt must fail");
    if !receipt_error.contains("policy_schema") {
        return Err("receipt self-test returned wrong missing field".to_string());
    }
    Ok(())
}

fn synthetic_outcome(name: &str, summary: &str, status: serde_json::Value) -> CargoOutcome {
    CargoOutcome {
        scenario: serde_json::json!({"Mutant": {"name": name}}),
        summary: summary.to_string(),
        phase_results: vec![PhaseResult {
            phase: "Test".to_string(),
            duration: 0.0,
            process_status: status,
        }],
    }
}
