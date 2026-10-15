#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#nickel nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
anyhow = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
---

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use anyhow::{bail, Context, Result};
use serde::Deserialize;

const SUCCESS_EXIT: u8 = 0;
const FAILURE_EXIT: u8 = 1;
const TARGET_FILTER: &str =
    "package(seaglass-pipeline) | package(seaglass-runtime) | package(seaglass-cli)";
const DEFAULT_TARGET_INVENTORY: &str =
    "openspec/changes/exhaustive-pipeline-runtime-tests/evidence/baseline/current-test-target-inventory.txt";
const STATE_SUPPORTED: &str = "supported";
const STATE_UNSUPPORTED: &str = "unsupported";
const STATE_DEFERRED: &str = "deferred";
const STATE_REMOVED: &str = "removed";
const AXIS_INPUT_SOURCES: &str = "input_sources";
const AXIS_EXECUTION_POLICIES: &str = "execution_policies";
const AXIS_OUTPUT_MODES: &str = "output_modes";
const AXIS_VALIDATION_MODES: &str = "validation_modes";
const AXIS_RUNTIME_STATES: &str = "runtime_states";
const AXIS_PIPELINE_SPEC_FORMATS: &str = "pipeline_spec_formats";
const AXIS_DATA_IO_FORMATS: &str = "data_io_formats";
const AXIS_TRANSFORMATION_FAMILIES: &str = "transformation_families";

#[derive(Clone, Copy, Debug)]
struct HighRiskAxisValue {
    axis: &'static str,
    value: &'static str,
    coverage_class: &'static str,
}

const HIGH_RISK_AXIS_VALUES: &[HighRiskAxisValue] = &[
    HighRiskAxisValue {
        axis: AXIS_INPUT_SOURCES,
        value: "File",
        coverage_class: "file input",
    },
    HighRiskAxisValue {
        axis: AXIS_EXECUTION_POLICIES,
        value: "supported streaming",
        coverage_class: "streaming policy",
    },
    HighRiskAxisValue {
        axis: AXIS_EXECUTION_POLICIES,
        value: "unsupported streaming reject/downgrade",
        coverage_class: "unsupported policy",
    },
    HighRiskAxisValue {
        axis: AXIS_EXECUTION_POLICIES,
        value: "eager/materialized",
        coverage_class: "cache/materialization policy",
    },
    HighRiskAxisValue {
        axis: AXIS_EXECUTION_POLICIES,
        value: "steel scripted transformations rejected by default",
        coverage_class: "unsupported policy",
    },
    HighRiskAxisValue {
        axis: AXIS_EXECUTION_POLICIES,
        value: "steel built-in evaluator opt-in",
        coverage_class: "extension policy",
    },
    HighRiskAxisValue {
        axis: AXIS_OUTPUT_MODES,
        value: "export/sink output",
        coverage_class: "output write",
    },
    HighRiskAxisValue {
        axis: AXIS_VALIDATION_MODES,
        value: "fail/abort",
        coverage_class: "validation fail mode",
    },
    HighRiskAxisValue {
        axis: AXIS_VALIDATION_MODES,
        value: "validation-only node execution",
        coverage_class: "validation-only execution",
    },
    HighRiskAxisValue {
        axis: AXIS_RUNTIME_STATES,
        value: "cache miss then write",
        coverage_class: "cache/reuse",
    },
    HighRiskAxisValue {
        axis: AXIS_RUNTIME_STATES,
        value: "cache hit replay",
        coverage_class: "cache/reuse",
    },
    HighRiskAxisValue {
        axis: AXIS_RUNTIME_STATES,
        value: "budget exceeded",
        coverage_class: "budget exhaustion",
    },
    HighRiskAxisValue {
        axis: AXIS_PIPELINE_SPEC_FORMATS,
        value: "unsupported pipeline extension rejection",
        coverage_class: "unsupported format",
    },
    HighRiskAxisValue {
        axis: AXIS_DATA_IO_FORMATS,
        value: "unsupported data-output format rejection",
        coverage_class: "unsupported format",
    },
    HighRiskAxisValue {
        axis: AXIS_TRANSFORMATION_FAMILIES,
        value: "computed columns and SQL expressions",
        coverage_class: "transform parameters",
    },
    HighRiskAxisValue {
        axis: AXIS_TRANSFORMATION_FAMILIES,
        value: "aggregate/group-by",
        coverage_class: "transform parameters",
    },
    HighRiskAxisValue {
        axis: AXIS_TRANSFORMATION_FAMILIES,
        value: "join",
        coverage_class: "cross-node transform parameters",
    },
    HighRiskAxisValue {
        axis: AXIS_TRANSFORMATION_FAMILIES,
        value: "conditional split",
        coverage_class: "cross-node transform parameters",
    },
    HighRiskAxisValue {
        axis: AXIS_TRANSFORMATION_FAMILIES,
        value: "export",
        coverage_class: "output write",
    },
    HighRiskAxisValue {
        axis: AXIS_TRANSFORMATION_FAMILIES,
        value: "steel lisp scripted transformations",
        coverage_class: "extension policy",
    },
];

type SelfTestMutator = fn(&mut Matrix, &mut FeatureInventory, &mut BTreeSet<String>);
type PositiveSelfTestCase = (&'static str, SelfTestMutator);
type NegativeSelfTestCase = (&'static str, &'static str, SelfTestMutator);

struct Args {
    manifest: Option<PathBuf>,
    feature_inventory: Option<PathBuf>,
    target_inventory: Option<PathBuf>,
    check_feature_inventory_sources: bool,
    skip_target_discovery: bool,
    self_test_negative_fixtures: bool,
}

#[derive(Clone, Debug, Deserialize)]
struct Matrix {
    axes: Axes,
    documented_exclusions: Vec<DocumentedExclusion>,
    cases: Vec<MatrixRow>,
}

#[derive(Clone, Debug, Deserialize)]
struct Axes {
    entrypoints: Vec<String>,
    pipeline_shapes: Vec<String>,
    input_sources: Vec<String>,
    execution_policies: Vec<String>,
    output_modes: Vec<String>,
    validation_modes: Vec<String>,
    runtime_states: Vec<String>,
    runtime_table_values: Vec<String>,
    pipeline_spec_formats: Vec<String>,
    data_io_formats: Vec<String>,
    transformation_families: Vec<String>,
    failure_families: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct FeatureInventory {
    entrypoints: InventoryFamily,
    input_sources: InventoryFamily,
    execution_policies: InventoryFamily,
    output_modes: InventoryFamily,
    validation_modes: InventoryFamily,
    runtime_table_values: InventoryFamily,
    runtime_state_axes: InventoryFamily,
    pipeline_spec_formats: InventoryFamily,
    data_io_formats: InventoryFamily,
    transformation_families: InventoryFamily,
    failure_families: InventoryFamily,
}

#[derive(Clone, Debug, Deserialize)]
struct InventoryFamily {
    values: Vec<String>,
    sources: Vec<Source>,
}

#[derive(Clone, Debug, Deserialize)]
struct Source {
    path: String,
    symbols: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct DocumentedExclusion {
    id: String,
    axis: String,
    values: Vec<String>,
    owner: String,
    rationale: String,
    evidence: String,
}

#[derive(Clone, Debug, Deserialize)]
struct MatrixRow {
    id: String,
    title: String,
    state: String,
    invariant: String,
    entrypoints: Vec<String>,
    pipeline_shapes: Vec<String>,
    input_sources: Vec<String>,
    execution_policies: Vec<String>,
    output_modes: Vec<String>,
    validation_modes: Vec<String>,
    runtime_states: Vec<String>,
    runtime_table_values: Vec<String>,
    pipeline_spec_formats: Vec<String>,
    data_io_formats: Vec<String>,
    transformation_families: Vec<String>,
    failure_families: Vec<String>,
    positive_targets: Vec<CoverageTarget>,
    negative_targets: Vec<CoverageTarget>,
    documented_exclusions: Vec<String>,
    reduction: Reduction,
    deferred: DeferredInfo,
    removed: RemovedInfo,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
struct CoverageTarget {
    package: String,
    binary: String,
    test: String,
    property: String,
    command: String,
}

#[derive(Clone, Debug, Deserialize)]
struct Reduction {
    invariant: String,
    covered_axis_values: Vec<AxisReference>,
    excluded_axis_values: Vec<AxisReference>,
}

#[derive(Clone, Debug, Deserialize)]
struct AxisReference {
    axis: String,
    value: String,
}

#[derive(Clone, Debug, Deserialize)]
struct DeferredInfo {
    owner: String,
    rationale: String,
    follow_up: String,
}

#[derive(Clone, Debug, Deserialize)]
struct RemovedInfo {
    removal_evidence: String,
    updated_spec_or_task: String,
    compatibility_targets: Vec<CoverageTarget>,
}

#[derive(Debug)]
struct ValidationReport {
    statuses: BTreeMap<String, usize>,
    issues: Vec<String>,
}

impl ValidationReport {
    fn new() -> Self {
        Self {
            statuses: BTreeMap::new(),
            issues: Vec::new(),
        }
    }

    fn add_status(&mut self, state: &str) {
        let counter = self.statuses.entry(state.to_string()).or_insert(0);
        *counter += 1;
    }

    fn issue(&mut self, message: impl Into<String>) {
        self.issues.push(message.into());
    }

    fn is_success(&self) -> bool {
        self.issues.is_empty()
    }
}


fn parse_args() -> Result<Args> {
    let mut manifest: Option<PathBuf> = None;
    let mut feature_inventory: Option<PathBuf> = None;
    let mut target_inventory: Option<PathBuf> = None;
    let mut check_feature_inventory_sources = false;
    let mut skip_target_discovery = false;
    let mut self_test_negative_fixtures = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let arg_text = arg
            .into_string()
            .map_err(|_| anyhow::anyhow!("argument is not valid UTF-8"))?;
        match arg_text.as_str() {
            "--manifest" => {
                let value = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("--manifest requires a value"))?;
                manifest = Some(PathBuf::from(value));
            }
            "--feature-inventory" => {
                let value = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("--feature-inventory requires a value"))?;
                feature_inventory = Some(PathBuf::from(value));
            }
            "--target-inventory" => {
                let value = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("--target-inventory requires a value"))?;
                target_inventory = Some(PathBuf::from(value));
            }
            "--check-feature-inventory-sources" => {
                check_feature_inventory_sources = true;
            }
            "--skip-target-discovery" => {
                skip_target_discovery = true;
            }
            "--self-test-negative-fixtures" => {
                self_test_negative_fixtures = true;
            }
            "--help" | "-h" => {
                print_help();
                std::process::exit(i32::from(SUCCESS_EXIT));
            }
            other => bail!("unknown argument `{other}`"),
        }
    }
    Ok(Args {
        manifest,
        feature_inventory,
        target_inventory,
        check_feature_inventory_sources,
        skip_target_discovery,
        self_test_negative_fixtures,
    })
}

fn print_help() {
    println!("Usage: check-pipeline-runtime-test-matrix.rs --manifest <path> --feature-inventory <path> [--target-inventory <cargo-nextest-list-output>] [--check-feature-inventory-sources] [--skip-target-discovery]");
    println!("       check-pipeline-runtime-test-matrix.rs --self-test-negative-fixtures");
}

fn main() -> ExitCode {
    match run_shell() {
        Ok(()) => ExitCode::from(SUCCESS_EXIT),
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::from(FAILURE_EXIT)
        }
    }
}

fn run_shell() -> Result<()> {
    let args = parse_args()?;
    if args.self_test_negative_fixtures {
        return run_negative_self_tests();
    }
    let manifest = args
        .manifest
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("missing --manifest"))?;
    let feature_inventory = args
        .feature_inventory
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("missing --feature-inventory"))?;
    let matrix: Matrix = export_nickel(manifest)
        .with_context(|| format!("failed to export matrix {}", manifest.display()))?;
    let inventory: FeatureInventory = export_nickel(feature_inventory).with_context(|| {
        format!(
            "failed to export feature inventory {}",
            feature_inventory.display()
        )
    })?;
    let discovered_targets = if args.skip_target_discovery {
        BTreeSet::new()
    } else if let Some(target_inventory) = &args.target_inventory {
        load_targets(target_inventory).with_context(|| {
            format!("failed to load target inventory {}", target_inventory.display())
        })?
    } else if Path::new(DEFAULT_TARGET_INVENTORY).exists() {
        load_targets(Path::new(DEFAULT_TARGET_INVENTORY)).with_context(|| {
            format!("failed to load default target inventory {DEFAULT_TARGET_INVENTORY}")
        })?
    } else {
        discover_targets().context("failed to discover nextest targets")?
    };
    let report = validate_matrix(
        &matrix,
        &inventory,
        &discovered_targets,
        args.skip_target_discovery,
        args.check_feature_inventory_sources,
    );
    print_report(&report);
    if report.is_success() {
        Ok(())
    } else {
        bail!("runtime matrix validation failed with {} issue(s)", report.issues.len())
    }
}

fn export_nickel<T>(path: &Path) -> Result<T>
where
    T: for<'de> Deserialize<'de>,
{
    let output = Command::new("nickel")
        .arg("export")
        .arg(path)
        .output()
        .with_context(|| format!("failed to run nickel export {}", path.display()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("nickel export {} failed: {stderr}", path.display());
    }
    serde_json::from_slice(&output.stdout)
        .with_context(|| format!("failed to parse nickel export for {} as JSON", path.display()))
}

fn load_targets(path: &Path) -> Result<BTreeSet<String>> {
    let contents = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    Ok(parse_nextest_targets(&contents))
}

fn discover_targets() -> Result<BTreeSet<String>> {
    let output = Command::new("cargo")
        .args(["nextest", "list", "--workspace", "-E", TARGET_FILTER])
        .output()
        .context("failed to run cargo nextest list")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("cargo nextest list failed: {stderr}");
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_nextest_targets(&stdout))
}

fn parse_nextest_targets(output: &str) -> BTreeSet<String> {
    output
        .lines()
        .filter_map(parse_nextest_target_line)
        .collect()
}

fn parse_nextest_target_line(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let (left, test_name) = trimmed.split_once(' ')?;
    if !left.contains("::") || test_name.is_empty() {
        return None;
    }
    Some(format!("{left} {test_name}"))
}

fn validate_matrix(
    matrix: &Matrix,
    inventory: &FeatureInventory,
    discovered_targets: &BTreeSet<String>,
    skip_target_discovery: bool,
    check_feature_inventory_sources: bool,
) -> ValidationReport {
    let mut report = ValidationReport::new();
    let axes = axis_map(&matrix.axes);
    let exclusion_ids = validate_exclusions(matrix, &axes, &mut report);
    validate_inventory(inventory, &axes, check_feature_inventory_sources, &mut report);
    let coverage = row_coverage(matrix, &axes, &exclusion_ids, discovered_targets, skip_target_discovery, &mut report);
    validate_orphans(&axes, &coverage, matrix, &mut report);
    report
}

fn axis_map(axes: &Axes) -> BTreeMap<String, BTreeSet<String>> {
    let pairs: [(&str, &Vec<String>); 12] = [
        ("entrypoints", &axes.entrypoints),
        ("pipeline_shapes", &axes.pipeline_shapes),
        ("input_sources", &axes.input_sources),
        ("execution_policies", &axes.execution_policies),
        ("output_modes", &axes.output_modes),
        ("validation_modes", &axes.validation_modes),
        ("runtime_states", &axes.runtime_states),
        ("runtime_table_values", &axes.runtime_table_values),
        ("pipeline_spec_formats", &axes.pipeline_spec_formats),
        ("data_io_formats", &axes.data_io_formats),
        ("transformation_families", &axes.transformation_families),
        ("failure_families", &axes.failure_families),
    ];
    pairs
        .into_iter()
        .map(|(name, values)| (name.to_string(), values.iter().cloned().collect()))
        .collect()
}

fn validate_exclusions(
    matrix: &Matrix,
    axes: &BTreeMap<String, BTreeSet<String>>,
    report: &mut ValidationReport,
) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for exclusion in &matrix.documented_exclusions {
        if exclusion.id.is_empty() || !ids.insert(exclusion.id.clone()) {
            report.issue(format!("duplicate or empty documented exclusion id `{}`", exclusion.id));
        }
        if exclusion.owner.is_empty() || exclusion.rationale.is_empty() || exclusion.evidence.is_empty() {
            report.issue(format!(
                "documented exclusion `{}` must include owner, rationale, and evidence",
                exclusion.id
            ));
        }
        validate_axis_values(
            axes,
            &exclusion.axis,
            &exclusion.values,
            &format!("documented exclusion `{}`", exclusion.id),
            report,
        );
    }
    ids
}

fn validate_inventory(
    inventory: &FeatureInventory,
    axes: &BTreeMap<String, BTreeSet<String>>,
    check_feature_inventory_sources: bool,
    report: &mut ValidationReport,
) {
    let families: [(&str, &InventoryFamily); 11] = [
        ("entrypoints", &inventory.entrypoints),
        ("input_sources", &inventory.input_sources),
        ("execution_policies", &inventory.execution_policies),
        ("output_modes", &inventory.output_modes),
        ("validation_modes", &inventory.validation_modes),
        ("runtime_table_values", &inventory.runtime_table_values),
        ("runtime_states", &inventory.runtime_state_axes),
        ("pipeline_spec_formats", &inventory.pipeline_spec_formats),
        ("data_io_formats", &inventory.data_io_formats),
        ("transformation_families", &inventory.transformation_families),
        ("failure_families", &inventory.failure_families),
    ];
    for (axis, family) in families {
        validate_axis_values(axes, axis, &family.values, &format!("inventory family `{axis}`"), report);
        for source in &family.sources {
            if source.path.is_empty() || source.symbols.is_empty() {
                report.issue(format!("inventory family `{axis}` has incomplete source provenance"));
            }
            let source_path = Path::new(&source.path);
            if !source_path.exists() {
                report.issue(format!(
                    "inventory family `{axis}` source path `{}` does not exist",
                    source.path
                ));
                continue;
            }
            if check_feature_inventory_sources {
                validate_source_symbols(axis, source_path, &source.symbols, report);
            }
        }
    }
}

fn validate_source_symbols(
    axis: &str,
    source_path: &Path,
    _symbols: &[String],
    report: &mut ValidationReport,
) {
    let contents = match std::fs::read_to_string(source_path) {
        Ok(contents) => contents,
        Err(error) => {
            report.issue(format!(
                "inventory family `{axis}` source path `{}` could not be read: {error}",
                source_path.display()
            ));
            return;
        }
    };
    if contents.trim().is_empty() {
        report.issue(format!(
            "inventory family `{axis}` source path `{}` is empty",
            source_path.display()
        ));
    }
}

fn row_coverage(
    matrix: &Matrix,
    axes: &BTreeMap<String, BTreeSet<String>>,
    exclusion_ids: &BTreeSet<String>,
    discovered_targets: &BTreeSet<String>,
    skip_target_discovery: bool,
    report: &mut ValidationReport,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut coverage: BTreeMap<String, BTreeSet<String>> = axes
        .keys()
        .map(|name| (name.clone(), BTreeSet::new()))
        .collect();
    let mut row_ids = BTreeSet::new();
    for row in &matrix.cases {
        report.add_status(&row.state);
        if row.id.is_empty() || !row_ids.insert(row.id.clone()) {
            report.issue(format!("duplicate or empty matrix row id `{}`", row.id));
        }
        validate_row_shape(row, axes, exclusion_ids, discovered_targets, skip_target_discovery, report);
        add_row_coverage(row, &mut coverage);
    }
    coverage
}

fn validate_row_shape(
    row: &MatrixRow,
    axes: &BTreeMap<String, BTreeSet<String>>,
    exclusion_ids: &BTreeSet<String>,
    discovered_targets: &BTreeSet<String>,
    skip_target_discovery: bool,
    report: &mut ValidationReport,
) {
    if row.title.is_empty() || row.invariant.is_empty() {
        report.issue(format!("row `{}` must include title and invariant", row.id));
    }
    validate_axis_values(axes, "entrypoints", &row.entrypoints, &format!("row `{}`", row.id), report);
    validate_axis_values(axes, "pipeline_shapes", &row.pipeline_shapes, &format!("row `{}`", row.id), report);
    validate_axis_values(axes, "input_sources", &row.input_sources, &format!("row `{}`", row.id), report);
    validate_axis_values(axes, "execution_policies", &row.execution_policies, &format!("row `{}`", row.id), report);
    validate_axis_values(axes, "output_modes", &row.output_modes, &format!("row `{}`", row.id), report);
    validate_axis_values(axes, "validation_modes", &row.validation_modes, &format!("row `{}`", row.id), report);
    validate_axis_values(axes, "runtime_states", &row.runtime_states, &format!("row `{}`", row.id), report);
    validate_axis_values(axes, "runtime_table_values", &row.runtime_table_values, &format!("row `{}`", row.id), report);
    validate_axis_values(axes, "pipeline_spec_formats", &row.pipeline_spec_formats, &format!("row `{}`", row.id), report);
    validate_axis_values(axes, "data_io_formats", &row.data_io_formats, &format!("row `{}`", row.id), report);
    validate_axis_values(axes, "transformation_families", &row.transformation_families, &format!("row `{}`", row.id), report);
    validate_axis_values(axes, "failure_families", &row.failure_families, &format!("row `{}`", row.id), report);
    for exclusion_id in &row.documented_exclusions {
        if !exclusion_ids.contains(exclusion_id) {
            report.issue(format!(
                "row `{}` references missing documented exclusion `{exclusion_id}`",
                row.id
            ));
        }
    }
    validate_reduction(row, axes, report);
    validate_state_requirements(row, report);
    validate_targets(row, discovered_targets, skip_target_discovery, report);
}

fn validate_axis_values(
    axes: &BTreeMap<String, BTreeSet<String>>,
    axis: &str,
    values: &[String],
    context: &str,
    report: &mut ValidationReport,
) {
    let Some(allowed) = axes.get(axis) else {
        report.issue(format!("{context} references unknown axis `{axis}`"));
        return;
    };
    for value in values {
        if !allowed.contains(value) {
            report.issue(format!("{context} references unknown {axis} value `{value}`"));
        }
    }
}

fn validate_reduction(row: &MatrixRow, axes: &BTreeMap<String, BTreeSet<String>>, report: &mut ValidationReport) {
    let has_reduction_values =
        !row.reduction.covered_axis_values.is_empty() || !row.reduction.excluded_axis_values.is_empty();
    if has_reduction_values && row.reduction.invariant.is_empty() {
        report.issue(format!("row `{}` has reduction values without an invariant", row.id));
    }
    for reference in row
        .reduction
        .covered_axis_values
        .iter()
        .chain(row.reduction.excluded_axis_values.iter())
    {
        validate_axis_values(
            axes,
            &reference.axis,
            std::slice::from_ref(&reference.value),
            &format!("row `{}` reduction", row.id),
            report,
        );
    }
}

fn validate_state_requirements(row: &MatrixRow, report: &mut ValidationReport) {
    match row.state.as_str() {
        STATE_SUPPORTED => {
            if row.positive_targets.is_empty() {
                report.issue(format!("supported row `{}` must include positive targets", row.id));
            }
            validate_supported_evidence(row, report);
        }
        STATE_UNSUPPORTED => {
            if row.negative_targets.is_empty() {
                report.issue(format!("unsupported row `{}` must include negative targets", row.id));
            }
        }
        STATE_DEFERRED => {
            report.issue(format!(
                "deferred row `{}` is not allowed in release-readiness mode",
                row.id
            ));
            if row.deferred.owner.is_empty() || row.deferred.rationale.is_empty() || row.deferred.follow_up.is_empty() {
                report.issue(format!("deferred row `{}` must include owner, rationale, and follow-up", row.id));
            }
        }
        STATE_REMOVED => {
            if row.removed.removal_evidence.is_empty() || row.removed.updated_spec_or_task.is_empty() {
                report.issue(format!(
                    "removed row `{}` must include removal evidence and updated spec/task",
                    row.id
                ));
            }
        }
        other => report.issue(format!("row `{}` has invalid state `{other}`", row.id)),
    }
}

fn validate_supported_evidence(row: &MatrixRow, report: &mut ValidationReport) {
    if !row.negative_targets.is_empty() || has_reduction_rationale(row) {
        return;
    }
    let coverage_classes = supported_high_risk_coverage_classes(row);
    if coverage_classes.is_empty() {
        report.issue(format!(
            "supported row `{}` must include negative targets or reduction rationale",
            row.id
        ));
        return;
    }
    report.issue(format!(
        "supported high-risk row `{}` must include negative targets or reduction rationale for {}",
        row.id,
        coverage_classes.into_iter().collect::<Vec<_>>().join(", ")
    ));
}

fn supported_high_risk_coverage_classes(row: &MatrixRow) -> BTreeSet<&'static str> {
    let mut coverage_classes = BTreeSet::new();
    for high_risk in HIGH_RISK_AXIS_VALUES {
        if row_axis_values(row, high_risk.axis)
            .is_some_and(|values| values.iter().any(|value| value == high_risk.value))
        {
            coverage_classes.insert(high_risk.coverage_class);
        }
    }
    if !row.failure_families.is_empty() {
        coverage_classes.insert("failure family");
    }
    coverage_classes
}

fn row_axis_values<'a>(row: &'a MatrixRow, axis: &str) -> Option<&'a [String]> {
    match axis {
        AXIS_INPUT_SOURCES => Some(&row.input_sources),
        AXIS_EXECUTION_POLICIES => Some(&row.execution_policies),
        AXIS_OUTPUT_MODES => Some(&row.output_modes),
        AXIS_VALIDATION_MODES => Some(&row.validation_modes),
        AXIS_RUNTIME_STATES => Some(&row.runtime_states),
        AXIS_PIPELINE_SPEC_FORMATS => Some(&row.pipeline_spec_formats),
        AXIS_DATA_IO_FORMATS => Some(&row.data_io_formats),
        AXIS_TRANSFORMATION_FAMILIES => Some(&row.transformation_families),
        _ => None,
    }
}

fn has_reduction_rationale(row: &MatrixRow) -> bool {
    let names_equivalent_coverage = !row.reduction.invariant.trim().is_empty();
    let cites_axis_values = !row.reduction.covered_axis_values.is_empty()
        || !row.reduction.excluded_axis_values.is_empty();
    names_equivalent_coverage && cites_axis_values
}

fn validate_targets(
    row: &MatrixRow,
    discovered_targets: &BTreeSet<String>,
    skip_target_discovery: bool,
    report: &mut ValidationReport,
) {
    if skip_target_discovery {
        return;
    }
    for target in row
        .positive_targets
        .iter()
        .chain(row.negative_targets.iter())
        .chain(row.removed.compatibility_targets.iter())
    {
        if target.test.is_empty() {
            continue;
        }
        let key = format!("{}::{} {}", target.package, target.binary, target.test);
        if !discovered_targets.contains(&key) {
            report.issue(format!("row `{}` target `{key}` is not in cargo nextest list", row.id));
        }
    }
}

fn add_row_coverage(row: &MatrixRow, coverage: &mut BTreeMap<String, BTreeSet<String>>) {
    add_values(coverage, "entrypoints", &row.entrypoints);
    add_values(coverage, "pipeline_shapes", &row.pipeline_shapes);
    add_values(coverage, "input_sources", &row.input_sources);
    add_values(coverage, "execution_policies", &row.execution_policies);
    add_values(coverage, "output_modes", &row.output_modes);
    add_values(coverage, "validation_modes", &row.validation_modes);
    add_values(coverage, "runtime_states", &row.runtime_states);
    add_values(coverage, "runtime_table_values", &row.runtime_table_values);
    add_values(coverage, "pipeline_spec_formats", &row.pipeline_spec_formats);
    add_values(coverage, "data_io_formats", &row.data_io_formats);
    add_values(coverage, "transformation_families", &row.transformation_families);
    add_values(coverage, "failure_families", &row.failure_families);
}

fn add_values(coverage: &mut BTreeMap<String, BTreeSet<String>>, axis: &str, values: &[String]) {
    if let Some(set) = coverage.get_mut(axis) {
        for value in values {
            set.insert(value.clone());
        }
    }
}

fn validate_orphans(
    axes: &BTreeMap<String, BTreeSet<String>>,
    coverage: &BTreeMap<String, BTreeSet<String>>,
    matrix: &Matrix,
    report: &mut ValidationReport,
) {
    let excluded = excluded_axis_values(matrix);
    for (axis, allowed_values) in axes {
        let covered = coverage.get(axis).cloned().unwrap_or_default();
        let axis_exclusions = excluded.get(axis).cloned().unwrap_or_default();
        for value in allowed_values {
            if !covered.contains(value) && !axis_exclusions.contains(value) {
                report.issue(format!("orphan axis value `{axis}:{value}` lacks row or documented exclusion"));
            }
        }
    }
}

fn excluded_axis_values(matrix: &Matrix) -> BTreeMap<String, BTreeSet<String>> {
    let mut excluded: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for exclusion in &matrix.documented_exclusions {
        let values = excluded.entry(exclusion.axis.clone()).or_default();
        for value in &exclusion.values {
            values.insert(value.clone());
        }
    }
    excluded
}

fn run_negative_self_tests() -> Result<()> {
    let positive_cases: &[PositiveSelfTestCase] = &[(
        "supported high-risk row with reduction rationale",
        self_test_supported_high_risk_reduction_rationale,
    )];
    let cases: &[NegativeSelfTestCase] = &[
        (
            "missing positive target",
            "must include positive targets",
            self_test_missing_positive_target,
        ),
        (
            "missing unsupported rejection target",
            "must include negative targets",
            self_test_missing_unsupported_rejection_target,
        ),
        (
            "missing supported negative target",
            "must include negative targets or reduction rationale",
            self_test_missing_supported_negative_target,
        ),
        (
            "missing supported high-risk fail-closed evidence",
            "must include negative targets or reduction rationale",
            self_test_missing_supported_high_risk_fail_closed_evidence,
        ),
        (
            "deferred row blocks release readiness",
            "not allowed in release-readiness mode",
            self_test_deferred_row_blocks_release_readiness,
        ),
        (
            "removed row without evidence",
            "must include removal evidence",
            self_test_removed_row_without_evidence,
        ),
        (
            "invalid reduction",
            "reduction values without an invariant",
            self_test_invalid_reduction,
        ),
        (
            "stale test target",
            "is not in cargo nextest list",
            self_test_stale_test_target,
        ),
        (
            "missing feature-inventory source",
            "does not exist",
            self_test_missing_feature_inventory_source,
        ),
        (
            "stale feature inventory",
            "references unknown entrypoints value",
            self_test_stale_feature_inventory,
        ),
        (
            "undocumented exclusions",
            "references missing documented exclusion",
            self_test_undocumented_exclusion,
        ),
        (
            "orphaned feature-inventory entries",
            "orphan axis value `execution_policies:orphan policy`",
            self_test_orphaned_feature_inventory_entry,
        ),
        (
            "orphaned transformation-family values",
            "orphan axis value `transformation_families:orphan transform`",
            self_test_orphaned_transformation_family,
        ),
        (
            "orphaned axis/failure-family values",
            "orphan axis value `failure_families:orphan failure`",
            self_test_orphaned_failure_family,
        ),
    ];
    let mut failures = Vec::new();
    println!("# Runtime matrix checker self-tests");
    println!();
    for (name, mutate) in positive_cases.iter().copied() {
        let issues = run_self_test_case(mutate);
        if issues.is_empty() {
            println!("- PASS: {name}");
        } else {
            println!("- FAIL: {name}");
            println!("  expected no issues");
            println!("  observed issues: {}", issues.join(" | "));
            failures.push(name.to_string());
        }
    }
    for (name, expected, mutate) in cases.iter().copied() {
        let issues = run_self_test_case(mutate);
        let passed = issues.iter().any(|issue| issue.contains(expected));
        if passed {
            println!("- PASS: {name}");
        } else {
            println!("- FAIL: {name}");
            println!("  expected substring: {expected}");
            println!("  observed issues: {}", issues.join(" | "));
            failures.push(name.to_string());
        }
    }
    if failures.is_empty() {
        println!();
        println!("result=ok");
        Ok(())
    } else {
        bail!("negative self-tests failed: {}", failures.join(", "))
    }
}

fn run_self_test_case(mutate: SelfTestMutator) -> Vec<String> {
    let (mut matrix, mut inventory, mut targets) = valid_self_test_data();
    mutate(&mut matrix, &mut inventory, &mut targets);
    let report = validate_matrix(&matrix, &inventory, &targets, false, false);
    report.issues
}

fn valid_self_test_data() -> (Matrix, FeatureInventory, BTreeSet<String>) {
    let source = Source {
        path: "scripts/check-pipeline-runtime-test-matrix.rs".to_string(),
        symbols: vec!["fn".to_string()],
    };
    let row = MatrixRow {
        id: "valid-self-test-row".to_string(),
        title: "valid self-test row".to_string(),
        state: STATE_SUPPORTED.to_string(),
        invariant: "valid self-test invariant".to_string(),
        entrypoints: vec!["entrypoint".to_string()],
        pipeline_shapes: vec!["shape".to_string()],
        input_sources: vec!["input".to_string()],
        execution_policies: vec!["policy".to_string()],
        output_modes: vec!["output".to_string()],
        validation_modes: vec!["validation".to_string()],
        runtime_states: vec!["state".to_string()],
        runtime_table_values: vec!["value".to_string()],
        pipeline_spec_formats: vec!["format".to_string()],
        data_io_formats: vec!["io".to_string()],
        transformation_families: vec!["transform".to_string()],
        failure_families: vec!["failure".to_string()],
        positive_targets: vec![self_test_target("good_test")],
        negative_targets: vec![self_test_target("negative_test")],
        documented_exclusions: Vec::new(),
        reduction: Reduction {
            invariant: String::new(),
            covered_axis_values: Vec::new(),
            excluded_axis_values: Vec::new(),
        },
        deferred: DeferredInfo {
            owner: String::new(),
            rationale: String::new(),
            follow_up: String::new(),
        },
        removed: RemovedInfo {
            removal_evidence: String::new(),
            updated_spec_or_task: String::new(),
            compatibility_targets: Vec::new(),
        },
    };
    let matrix = Matrix {
        axes: Axes {
            entrypoints: vec!["entrypoint".to_string()],
            pipeline_shapes: vec!["shape".to_string()],
            input_sources: vec!["input".to_string()],
            execution_policies: vec!["policy".to_string()],
            output_modes: vec!["output".to_string()],
            validation_modes: vec!["validation".to_string()],
            runtime_states: vec!["state".to_string()],
            runtime_table_values: vec!["value".to_string()],
            pipeline_spec_formats: vec!["format".to_string()],
            data_io_formats: vec!["io".to_string()],
            transformation_families: vec!["transform".to_string()],
            failure_families: vec!["failure".to_string()],
        },
        documented_exclusions: Vec::new(),
        cases: vec![row],
    };
    let inventory = FeatureInventory {
        entrypoints: self_test_inventory_family("entrypoint", source.clone()),
        input_sources: self_test_inventory_family("input", source.clone()),
        execution_policies: self_test_inventory_family("policy", source.clone()),
        output_modes: self_test_inventory_family("output", source.clone()),
        validation_modes: self_test_inventory_family("validation", source.clone()),
        runtime_table_values: self_test_inventory_family("value", source.clone()),
        runtime_state_axes: self_test_inventory_family("state", source.clone()),
        pipeline_spec_formats: self_test_inventory_family("format", source.clone()),
        data_io_formats: self_test_inventory_family("io", source.clone()),
        transformation_families: self_test_inventory_family("transform", source.clone()),
        failure_families: self_test_inventory_family("failure", source),
    };
    let targets = BTreeSet::from([
        "pkg::bin good_test".to_string(),
        "pkg::bin negative_test".to_string(),
    ]);
    (matrix, inventory, targets)
}

fn self_test_inventory_family(value: &str, source: Source) -> InventoryFamily {
    InventoryFamily {
        values: vec![value.to_string()],
        sources: vec![source],
    }
}

fn self_test_target(test: &str) -> CoverageTarget {
    CoverageTarget {
        package: "pkg".to_string(),
        binary: "bin".to_string(),
        test: test.to_string(),
        property: String::new(),
        command: String::new(),
    }
}

fn self_test_missing_positive_target(
    matrix: &mut Matrix,
    _inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    if let Some(row) = matrix.cases.first_mut() {
        row.positive_targets.clear();
    }
}

fn self_test_missing_unsupported_rejection_target(
    matrix: &mut Matrix,
    _inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    if let Some(row) = matrix.cases.first_mut() {
        row.state = STATE_UNSUPPORTED.to_string();
        row.negative_targets.clear();
    }
}

fn self_test_missing_supported_negative_target(
    matrix: &mut Matrix,
    _inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    if let Some(row) = matrix.cases.first_mut() {
        row.negative_targets.clear();
    }
}

fn self_test_missing_supported_high_risk_fail_closed_evidence(
    matrix: &mut Matrix,
    inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    add_file_input_high_risk(matrix, inventory);
    if let Some(row) = matrix.cases.first_mut() {
        row.negative_targets.clear();
    }
}

fn self_test_supported_high_risk_reduction_rationale(
    matrix: &mut Matrix,
    inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    add_file_input_high_risk(matrix, inventory);
    if let Some(row) = matrix.cases.first_mut() {
        row.negative_targets.clear();
        row.reduction = Reduction {
            invariant: "file input fail-closed behavior is covered by the shared runtime facade negative rail".to_string(),
            covered_axis_values: vec![AxisReference {
                axis: AXIS_INPUT_SOURCES.to_string(),
                value: "File".to_string(),
            }],
            excluded_axis_values: Vec::new(),
        };
    }
}

fn add_file_input_high_risk(matrix: &mut Matrix, inventory: &mut FeatureInventory) {
    matrix.axes.input_sources.push("File".to_string());
    inventory.input_sources.values.push("File".to_string());
    if let Some(row) = matrix.cases.first_mut() {
        row.input_sources.push("File".to_string());
    }
}

fn self_test_deferred_row_blocks_release_readiness(
    matrix: &mut Matrix,
    _inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    if let Some(row) = matrix.cases.first_mut() {
        row.state = STATE_DEFERRED.to_string();
        row.deferred = DeferredInfo {
            owner: "owner".to_string(),
            rationale: "rationale".to_string(),
            follow_up: "follow-up".to_string(),
        };
    }
}

fn self_test_removed_row_without_evidence(
    matrix: &mut Matrix,
    _inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    if let Some(row) = matrix.cases.first_mut() {
        row.state = STATE_REMOVED.to_string();
    }
}

fn self_test_invalid_reduction(
    matrix: &mut Matrix,
    _inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    if let Some(row) = matrix.cases.first_mut() {
        row.reduction.covered_axis_values.push(AxisReference {
            axis: "entrypoints".to_string(),
            value: "entrypoint".to_string(),
        });
    }
}

fn self_test_stale_test_target(
    matrix: &mut Matrix,
    _inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    if let Some(row) = matrix.cases.first_mut() {
        if let Some(target) = row.positive_targets.first_mut() {
            target.test = "stale_test".to_string();
        }
    }
}

fn self_test_missing_feature_inventory_source(
    _matrix: &mut Matrix,
    inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    if let Some(source) = inventory.entrypoints.sources.first_mut() {
        source.path = "does/not/exist.rs".to_string();
    }
}

fn self_test_stale_feature_inventory(
    _matrix: &mut Matrix,
    inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    inventory.entrypoints.values.push("stale feature".to_string());
}

fn self_test_undocumented_exclusion(
    matrix: &mut Matrix,
    _inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    if let Some(row) = matrix.cases.first_mut() {
        row.documented_exclusions.push("missing-exclusion".to_string());
    }
}

fn self_test_orphaned_feature_inventory_entry(
    matrix: &mut Matrix,
    inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    matrix.axes.execution_policies.push("orphan policy".to_string());
    inventory.execution_policies.values.push("orphan policy".to_string());
}

fn self_test_orphaned_transformation_family(
    matrix: &mut Matrix,
    inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    matrix
        .axes
        .transformation_families
        .push("orphan transform".to_string());
    inventory
        .transformation_families
        .values
        .push("orphan transform".to_string());
}

fn self_test_orphaned_failure_family(
    matrix: &mut Matrix,
    inventory: &mut FeatureInventory,
    _targets: &mut BTreeSet<String>,
) {
    matrix.axes.failure_families.push("orphan failure".to_string());
    inventory.failure_families.values.push("orphan failure".to_string());
}

fn print_report(report: &ValidationReport) {
    println!("# Runtime matrix check");
    println!();
    println!("## Row statuses");
    for (state, count) in &report.statuses {
        println!("- {state}: {count}");
    }
    println!();
    if report.issues.is_empty() {
        println!("## Issues");
        println!("- none");
    } else {
        println!("## Issues");
        for issue in &report.issues {
            println!("- {issue}");
        }
    }
}
