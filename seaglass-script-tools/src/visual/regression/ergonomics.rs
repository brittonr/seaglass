use std::collections::HashSet;
use std::fmt;

const DEFAULT_PIXEL_THRESHOLD: u32 = 100;
const CONNECTED_PIPELINE_PIXEL_THRESHOLD: u32 = 35_000;
const MAX_REVIEWABLE_PIXEL_THRESHOLD: u32 = 100_000;
const PNG_EXTENSION: &str = ".png";
const VISUAL_CAPTURES_DIR: &str = "tests/visual/captures";
const VISUAL_BASELINES_DIR: &str = "tests/visual/baselines";
const VISUAL_DIFFS_DIR: &str = "tests/visual/diffs";
const DEFAULT_VIEWPORT_CONFIG: &str = "OMP bridge viewport screenshot with seaglass-test-harness e2e defaults; app/driver overrides come from tests/e2e_config.ncl";
const DRY_RUN_MODE_LABEL: &str = "DRY-RUN";
const EXECUTE_MODE_LABEL: &str = "EXECUTE";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureScope {
    WholePage { rationale: &'static str },
    Region { test_id: &'static str },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisualCaptureFact {
    pub baseline_name: &'static str,
    pub source_test: &'static str,
    pub target: &'static str,
    pub scope: CaptureScope,
    pub threshold_pixels: u32,
    pub viewport_config: &'static str,
}

pub const VISUAL_CAPTURE_FACTS: &[VisualCaptureFact] = &[
    VisualCaptureFact {
        baseline_name: "pipeline_editor",
        source_test: "visual_pipeline_editor",
        target: "Pipeline editor shell",
        scope: CaptureScope::WholePage {
            rationale:
                "The oracle covers the coordinated editor chrome, data table, and panel layout.",
        },
        threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
        viewport_config: DEFAULT_VIEWPORT_CONFIG,
    },
    VisualCaptureFact {
        baseline_name: "flow_view",
        source_test: "visual_flow_view",
        target: "Flow canvas default state",
        scope: CaptureScope::WholePage {
            rationale:
                "The oracle verifies the whole flow canvas and surrounding navigation state.",
        },
        threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
        viewport_config: DEFAULT_VIEWPORT_CONFIG,
    },
    VisualCaptureFact {
        baseline_name: "visual_empty_pipeline",
        source_test: "visual_empty_pipeline",
        target: "Empty flow canvas",
        scope: CaptureScope::WholePage {
            rationale:
                "The empty-canvas message and surrounding flow chrome form the reviewed state.",
        },
        threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
        viewport_config: DEFAULT_VIEWPORT_CONFIG,
    },
    VisualCaptureFact {
        baseline_name: "visual_connected_pipeline",
        source_test: "visual_connected_pipeline",
        target: "Connected two-node flow",
        scope: CaptureScope::WholePage {
            rationale:
                "The edge, node placement, and canvas context are the combined visual oracle.",
        },
        threshold_pixels: CONNECTED_PIPELINE_PIXEL_THRESHOLD,
        viewport_config: DEFAULT_VIEWPORT_CONFIG,
    },
    VisualCaptureFact {
        baseline_name: "visual_sql_editor_open",
        source_test: "visual_sql_editor_open",
        target: "SQL query editor opened from imported pipeline",
        scope: CaptureScope::WholePage {
            rationale:
                "The imported pipeline, selected node, and editor panel are reviewed together.",
        },
        threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
        viewport_config: DEFAULT_VIEWPORT_CONFIG,
    },
    VisualCaptureFact {
        baseline_name: "columns_tab",
        source_test: "visual_columns_tab",
        target: "Column management tab",
        scope: CaptureScope::WholePage {
            rationale:
                "The tab switch changes the full editor layout and selected navigation state.",
        },
        threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
        viewport_config: DEFAULT_VIEWPORT_CONFIG,
    },
    VisualCaptureFact {
        baseline_name: "validation_panel",
        source_test: "visual_validation_panel",
        target: "Validation panel",
        scope: CaptureScope::Region {
            test_id: "validation-panel",
        },
        threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
        viewport_config: DEFAULT_VIEWPORT_CONFIG,
    },
    VisualCaptureFact {
        baseline_name: "region_data_table",
        source_test: "visual_data_table_region",
        target: "Data table region",
        scope: CaptureScope::Region {
            test_id: "data-table",
        },
        threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
        viewport_config: DEFAULT_VIEWPORT_CONFIG,
    },
    VisualCaptureFact {
        baseline_name: "region_status_bar",
        source_test: "visual_status_bar_region",
        target: "Status bar region",
        scope: CaptureScope::Region {
            test_id: "status-bar",
        },
        threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
        viewport_config: DEFAULT_VIEWPORT_CONFIG,
    },
    VisualCaptureFact {
        baseline_name: "region_transformation_controls",
        source_test: "visual_transformation_controls_region",
        target: "Transformation controls region",
        scope: CaptureScope::Region {
            test_id: "transformation-controls",
        },
        threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
        viewport_config: DEFAULT_VIEWPORT_CONFIG,
    },
    VisualCaptureFact {
        baseline_name: "post_apply",
        source_test: "visual_post_apply",
        target: "Editor after applying the current pipeline",
        scope: CaptureScope::WholePage {
            rationale:
                "The applied data, editor chrome, and status context are the reviewed state.",
        },
        threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
        viewport_config: DEFAULT_VIEWPORT_CONFIG,
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisualMetadataDiagnostic {
    MissingField {
        baseline_name: &'static str,
        field: &'static str,
    },
    MissingWholePageRationale {
        baseline_name: &'static str,
    },
    InvalidThreshold {
        baseline_name: &'static str,
        threshold_pixels: u32,
    },
    DuplicateBaseline {
        baseline_name: &'static str,
    },
}

impl fmt::Display for VisualMetadataDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField {
                baseline_name,
                field,
            } => write!(
                formatter,
                "visual metadata for {baseline_name} missing {field}"
            ),
            Self::MissingWholePageRationale { baseline_name } => write!(
                formatter,
                "whole-page visual metadata for {baseline_name} missing rationale"
            ),
            Self::InvalidThreshold {
                baseline_name,
                threshold_pixels,
            } => write!(
                formatter,
                "visual metadata for {baseline_name} has invalid threshold {threshold_pixels}"
            ),
            Self::DuplicateBaseline { baseline_name } => {
                write!(
                    formatter,
                    "visual metadata duplicates baseline {baseline_name}"
                )
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalMode {
    DryRun,
    Execute,
}

impl ApprovalMode {
    fn label(self) -> &'static str {
        match self {
            Self::DryRun => DRY_RUN_MODE_LABEL,
            Self::Execute => EXECUTE_MODE_LABEL,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalArgs {
    pub mode: ApprovalMode,
    pub requested_baselines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApprovalDiagnostic {
    BroadSelectionRejected {
        arg: String,
    },
    ConflictingModes,
    DuplicateBaseline {
        baseline_name: String,
    },
    InvalidInventory {
        diagnostics: Vec<VisualMetadataDiagnostic>,
    },
    MissingBaselineSelection,
    MissingCapture {
        baseline_name: String,
        capture_path: String,
    },
    MissingFlagValue {
        flag: String,
    },
    UnknownArgument {
        arg: String,
    },
    UnknownBaseline {
        baseline_name: String,
    },
    UnsafeBaselineName {
        baseline_name: String,
    },
}

impl fmt::Display for ApprovalDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BroadSelectionRejected { arg } => {
                write!(formatter, "broad visual baseline selection rejected: {arg}")
            }
            Self::ConflictingModes => {
                write!(formatter, "--dry-run and --execute cannot be combined")
            }
            Self::DuplicateBaseline { baseline_name } => {
                write!(
                    formatter,
                    "visual baseline requested more than once: {baseline_name}"
                )
            }
            Self::InvalidInventory { diagnostics } => {
                write!(formatter, "visual inventory invalid: ")?;
                for diagnostic in diagnostics {
                    write!(formatter, "[{diagnostic}]")?;
                }
                Ok(())
            }
            Self::MissingBaselineSelection => write!(
                formatter,
                "no visual baselines selected; pass --baseline <name> for each expected update"
            ),
            Self::MissingCapture {
                baseline_name,
                capture_path,
            } => write!(
                formatter,
                "selected visual baseline {baseline_name} has no capture at {capture_path}"
            ),
            Self::MissingFlagValue { flag } => write!(formatter, "missing value for {flag}"),
            Self::UnknownArgument { arg } => write!(formatter, "unknown argument {arg}"),
            Self::UnknownBaseline { baseline_name } => {
                write!(
                    formatter,
                    "unowned visual baseline requested: {baseline_name}"
                )
            }
            Self::UnsafeBaselineName { baseline_name } => {
                write!(
                    formatter,
                    "unsafe visual baseline name rejected: {baseline_name}"
                )
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalRequest<'a> {
    pub mode: ApprovalMode,
    pub requested_baselines: &'a [String],
    pub capture_files: &'a [String],
    pub facts: &'a [VisualCaptureFact],
    pub captures_dir: &'a str,
    pub baselines_dir: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaselineUpdate {
    pub baseline_name: String,
    pub capture_path: String,
    pub baseline_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalPlan {
    pub mode: ApprovalMode,
    pub updates: Vec<BaselineUpdate>,
}

pub fn validate_capture_facts(
    facts: &[VisualCaptureFact],
) -> Result<(), Vec<VisualMetadataDiagnostic>> {
    let mut diagnostics = Vec::new();
    let mut seen = HashSet::new();

    for fact in facts {
        validate_required_field(
            fact.baseline_name,
            fact.baseline_name,
            "baseline_name",
            &mut diagnostics,
        );
        validate_required_field(
            fact.baseline_name,
            fact.source_test,
            "source_test",
            &mut diagnostics,
        );
        validate_required_field(fact.baseline_name, fact.target, "target", &mut diagnostics);
        validate_required_field(
            fact.baseline_name,
            fact.viewport_config,
            "viewport_config",
            &mut diagnostics,
        );
        if fact.threshold_pixels > MAX_REVIEWABLE_PIXEL_THRESHOLD {
            diagnostics.push(VisualMetadataDiagnostic::InvalidThreshold {
                baseline_name: fact.baseline_name,
                threshold_pixels: fact.threshold_pixels,
            });
        }
        match fact.scope {
            CaptureScope::WholePage { rationale } => {
                if rationale.trim().is_empty() {
                    diagnostics.push(VisualMetadataDiagnostic::MissingWholePageRationale {
                        baseline_name: fact.baseline_name,
                    });
                }
            }
            CaptureScope::Region { test_id } => {
                validate_required_field(
                    fact.baseline_name,
                    test_id,
                    "region test_id",
                    &mut diagnostics,
                );
            }
        }
        if !seen.insert(fact.baseline_name) {
            diagnostics.push(VisualMetadataDiagnostic::DuplicateBaseline {
                baseline_name: fact.baseline_name,
            });
        }
    }

    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(diagnostics)
    }
}

pub fn render_capture_inventory(facts: &[VisualCaptureFact]) -> String {
    let mut output = String::new();
    output.push_str("# Visual capture map\n\n");
    output.push_str("This inventory documents capture intent, metadata fields, and approval ownership for visual regression baselines.\n\n");
    output.push_str("| Baseline | Source test | Scope | Target / region | Threshold | Viewport/config | Rationale or update path |\n");
    output.push_str("| --- | --- | --- | --- | ---: | --- | --- |\n");
    for fact in facts {
        let (scope, target, rationale) = scope_inventory_fields(*fact);
        output.push_str(&format!(
            "| `{}` | `{}` | {} | {} | {} | {} | {} |\n",
            fact.baseline_name,
            fact.source_test,
            scope,
            target,
            fact.threshold_pixels,
            fact.viewport_config,
            rationale
        ));
    }
    output.push_str("\n## Approval ownership\n\n");
    output.push_str(&format!(
        "Approved updates MUST be selected explicitly with `scripts/update_visual_baselines.sh --dry-run --baseline <name>` before `--execute`. Captures come from `{VISUAL_CAPTURES_DIR}`, baselines from `{VISUAL_BASELINES_DIR}`, and diffs/reports from `{VISUAL_DIFFS_DIR}`.\n"
    ));
    output
}

pub fn parse_approval_args(args: &[String]) -> Result<ApprovalArgs, ApprovalDiagnostic> {
    let mut mode = ApprovalMode::DryRun;
    let mut explicit_dry_run = false;
    let mut explicit_execute = false;
    let mut requested_baselines = Vec::new();
    let mut index = 0usize;

    while index < args.len() {
        let arg = &args[index];
        match arg.as_str() {
            "--dry-run" => {
                explicit_dry_run = true;
                mode = ApprovalMode::DryRun;
                index = index.saturating_add(1);
            }
            "--execute" => {
                explicit_execute = true;
                mode = ApprovalMode::Execute;
                index = index.saturating_add(1);
            }
            "--baseline" => {
                let value_index = index.saturating_add(1);
                let Some(value) = args.get(value_index) else {
                    return Err(ApprovalDiagnostic::MissingFlagValue { flag: arg.clone() });
                };
                requested_baselines.push(value.clone());
                index = value_index.saturating_add(1);
            }
            "--all" | "*" => {
                return Err(ApprovalDiagnostic::BroadSelectionRejected { arg: arg.clone() });
            }
            _ if arg.starts_with('-') => {
                return Err(ApprovalDiagnostic::UnknownArgument { arg: arg.clone() });
            }
            _ => {
                return Err(ApprovalDiagnostic::UnknownArgument { arg: arg.clone() });
            }
        }
    }

    if explicit_dry_run && explicit_execute {
        return Err(ApprovalDiagnostic::ConflictingModes);
    }
    if requested_baselines.is_empty() {
        return Err(ApprovalDiagnostic::MissingBaselineSelection);
    }

    Ok(ApprovalArgs {
        mode,
        requested_baselines,
    })
}

pub fn plan_baseline_approval(
    request: ApprovalRequest<'_>,
) -> Result<ApprovalPlan, ApprovalDiagnostic> {
    validate_capture_facts(request.facts)
        .map_err(|diagnostics| ApprovalDiagnostic::InvalidInventory { diagnostics })?;

    let owned: HashSet<&str> = request
        .facts
        .iter()
        .map(|fact| fact.baseline_name)
        .collect();
    let capture_files: HashSet<&str> = request.capture_files.iter().map(String::as_str).collect();
    let mut seen = HashSet::new();
    let mut updates = Vec::new();

    for baseline_name in request.requested_baselines {
        if !is_safe_baseline_name(baseline_name) {
            return Err(ApprovalDiagnostic::UnsafeBaselineName {
                baseline_name: baseline_name.clone(),
            });
        }
        if !seen.insert(baseline_name.as_str()) {
            return Err(ApprovalDiagnostic::DuplicateBaseline {
                baseline_name: baseline_name.clone(),
            });
        }
        if !owned.contains(baseline_name.as_str()) {
            return Err(ApprovalDiagnostic::UnknownBaseline {
                baseline_name: baseline_name.clone(),
            });
        }
        let capture_file = format!("{baseline_name}{PNG_EXTENSION}");
        let capture_path = join_visual_path(request.captures_dir, &capture_file);
        if !capture_files.contains(capture_file.as_str()) {
            return Err(ApprovalDiagnostic::MissingCapture {
                baseline_name: baseline_name.clone(),
                capture_path,
            });
        }
        updates.push(BaselineUpdate {
            baseline_name: baseline_name.clone(),
            baseline_path: join_visual_path(request.baselines_dir, &capture_file),
            capture_path,
        });
    }

    Ok(ApprovalPlan {
        mode: request.mode,
        updates,
    })
}

pub fn render_approval_plan(plan: &ApprovalPlan) -> String {
    let mut output = String::new();
    output.push_str(&format!(
        "# Visual baseline approval plan ({})\n\n",
        plan.mode.label()
    ));
    output.push_str(&format!("Planned updates: {}\n\n", plan.updates.len()));
    output.push_str("| Baseline | Capture | Baseline path |\n");
    output.push_str("| --- | --- | --- |\n");
    for update in &plan.updates {
        output.push_str(&format!(
            "| `{}` | `{}` | `{}` |\n",
            update.baseline_name, update.capture_path, update.baseline_path
        ));
    }
    output
}

pub fn default_captures_dir() -> &'static str {
    VISUAL_CAPTURES_DIR
}

pub fn default_baselines_dir() -> &'static str {
    VISUAL_BASELINES_DIR
}

fn validate_required_field(
    baseline_name: &'static str,
    value: &'static str,
    field: &'static str,
    diagnostics: &mut Vec<VisualMetadataDiagnostic>,
) {
    if value.trim().is_empty() {
        diagnostics.push(VisualMetadataDiagnostic::MissingField {
            baseline_name,
            field,
        });
    }
}

fn scope_inventory_fields(fact: VisualCaptureFact) -> (&'static str, String, &'static str) {
    match fact.scope {
        CaptureScope::WholePage { rationale } => ("whole-page", fact.target.to_string(), rationale),
        CaptureScope::Region { test_id } => (
            "region",
            format!("{} (`data-testid={test_id}`)", fact.target),
            "Region capture; update only the owned baseline named in this row.",
        ),
    }
}

fn join_visual_path(dir: &str, file: &str) -> String {
    format!("{}/{}", dir.trim_end_matches('/'), file)
}

fn is_safe_baseline_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '-'
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_FACT_COUNT: usize = 11;
    const OVERSIZED_THRESHOLD: u32 = MAX_REVIEWABLE_PIXEL_THRESHOLD + 1;

    #[test]
    fn inventory_metadata_accepts_current_visual_baselines() {
        let result = validate_capture_facts(VISUAL_CAPTURE_FACTS);

        assert!(result.is_ok());
        assert_eq!(VISUAL_CAPTURE_FACTS.len(), EXPECTED_FACT_COUNT);
    }

    #[test]
    fn capture_inventory_renders_region_and_whole_page_intent() {
        let inventory = render_capture_inventory(VISUAL_CAPTURE_FACTS);

        assert!(inventory.contains("`pipeline_editor`"));
        assert!(inventory.contains("whole-page"));
        assert!(inventory.contains("`region_data_table`"));
        assert!(inventory.contains("data-testid=data-table"));
        assert!(inventory.contains("--dry-run --baseline <name>"));
    }

    #[test]
    fn metadata_rejects_whole_page_without_rationale() {
        let facts = [VisualCaptureFact {
            baseline_name: "legacy_page",
            source_test: "visual_legacy_page",
            target: "Legacy page",
            scope: CaptureScope::WholePage { rationale: "" },
            threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
            viewport_config: DEFAULT_VIEWPORT_CONFIG,
        }];

        let diagnostics = validate_capture_facts(&facts).expect_err("rationale required");

        assert!(matches!(
            diagnostics.as_slice(),
            [VisualMetadataDiagnostic::MissingWholePageRationale {
                baseline_name: "legacy_page"
            }]
        ));
    }

    #[test]
    fn metadata_rejects_missing_region_target() {
        let facts = [VisualCaptureFact {
            baseline_name: "region_missing",
            source_test: "visual_region_missing",
            target: "Region missing",
            scope: CaptureScope::Region { test_id: "" },
            threshold_pixels: DEFAULT_PIXEL_THRESHOLD,
            viewport_config: DEFAULT_VIEWPORT_CONFIG,
        }];

        let diagnostics = validate_capture_facts(&facts).expect_err("region target required");

        assert!(diagnostics.iter().any(|diagnostic| matches!(
            diagnostic,
            VisualMetadataDiagnostic::MissingField {
                baseline_name: "region_missing",
                field: "region test_id"
            }
        )));
    }

    #[test]
    fn metadata_rejects_invalid_threshold() {
        let facts = [VisualCaptureFact {
            baseline_name: "too_broad",
            source_test: "visual_too_broad",
            target: "Too broad",
            scope: CaptureScope::WholePage {
                rationale: "exercise threshold validation",
            },
            threshold_pixels: OVERSIZED_THRESHOLD,
            viewport_config: DEFAULT_VIEWPORT_CONFIG,
        }];

        let diagnostics = validate_capture_facts(&facts).expect_err("threshold bounded");

        assert!(matches!(
            diagnostics.as_slice(),
            [VisualMetadataDiagnostic::InvalidThreshold {
                baseline_name: "too_broad",
                threshold_pixels: OVERSIZED_THRESHOLD
            }]
        ));
    }

    #[test]
    fn approval_args_accept_explicit_dry_run_plan() {
        let args = vec![
            "--dry-run".to_string(),
            "--baseline".to_string(),
            "region_data_table".to_string(),
        ];

        let parsed = parse_approval_args(&args).expect("args valid");

        assert_eq!(parsed.mode, ApprovalMode::DryRun);
        assert_eq!(parsed.requested_baselines, ["region_data_table"]);
    }

    #[test]
    fn approval_args_accept_explicit_execute_plan() {
        let args = vec![
            "--execute".to_string(),
            "--baseline".to_string(),
            "validation_panel".to_string(),
        ];

        let parsed = parse_approval_args(&args).expect("args valid");

        assert_eq!(parsed.mode, ApprovalMode::Execute);
        assert_eq!(parsed.requested_baselines, ["validation_panel"]);
    }

    #[test]
    fn approval_args_reject_broad_selection() {
        let args = vec!["--all".to_string()];

        let error = parse_approval_args(&args).expect_err("broad update rejected");

        assert!(matches!(
            error,
            ApprovalDiagnostic::BroadSelectionRejected { .. }
        ));
    }

    #[test]
    fn approval_args_reject_missing_selection() {
        let args = vec!["--dry-run".to_string()];

        let error = parse_approval_args(&args).expect_err("selection required");

        assert!(matches!(
            error,
            ApprovalDiagnostic::MissingBaselineSelection
        ));
    }

    #[test]
    fn approval_plan_accepts_expected_capture() {
        let requested = vec!["region_data_table".to_string()];
        let capture_files = vec!["region_data_table.png".to_string()];

        let plan = plan_baseline_approval(ApprovalRequest {
            mode: ApprovalMode::DryRun,
            requested_baselines: &requested,
            capture_files: &capture_files,
            facts: VISUAL_CAPTURE_FACTS,
            captures_dir: VISUAL_CAPTURES_DIR,
            baselines_dir: VISUAL_BASELINES_DIR,
        })
        .expect("plan valid");

        assert_eq!(plan.updates.len(), 1);
        assert_eq!(
            plan.updates[0].capture_path,
            "tests/visual/captures/region_data_table.png"
        );
        assert_eq!(
            plan.updates[0].baseline_path,
            "tests/visual/baselines/region_data_table.png"
        );
    }

    #[test]
    fn approval_plan_rejects_unknown_baseline() {
        let requested = vec!["unexpected".to_string()];
        let capture_files = vec!["unexpected.png".to_string()];

        let error = plan_baseline_approval(ApprovalRequest {
            mode: ApprovalMode::DryRun,
            requested_baselines: &requested,
            capture_files: &capture_files,
            facts: VISUAL_CAPTURE_FACTS,
            captures_dir: VISUAL_CAPTURES_DIR,
            baselines_dir: VISUAL_BASELINES_DIR,
        })
        .expect_err("unknown baseline rejected");

        assert!(matches!(error, ApprovalDiagnostic::UnknownBaseline { .. }));
    }

    #[test]
    fn approval_plan_rejects_unsafe_baseline_name() {
        let requested = vec!["../escape".to_string()];
        let capture_files = vec!["../escape.png".to_string()];

        let error = plan_baseline_approval(ApprovalRequest {
            mode: ApprovalMode::DryRun,
            requested_baselines: &requested,
            capture_files: &capture_files,
            facts: VISUAL_CAPTURE_FACTS,
            captures_dir: VISUAL_CAPTURES_DIR,
            baselines_dir: VISUAL_BASELINES_DIR,
        })
        .expect_err("path traversal rejected");

        assert!(matches!(
            error,
            ApprovalDiagnostic::UnsafeBaselineName { .. }
        ));
    }

    #[test]
    fn approval_plan_rejects_missing_capture() {
        let requested = vec!["region_data_table".to_string()];
        let capture_files = Vec::new();

        let error = plan_baseline_approval(ApprovalRequest {
            mode: ApprovalMode::DryRun,
            requested_baselines: &requested,
            capture_files: &capture_files,
            facts: VISUAL_CAPTURE_FACTS,
            captures_dir: VISUAL_CAPTURES_DIR,
            baselines_dir: VISUAL_BASELINES_DIR,
        })
        .expect_err("missing capture rejected");

        assert!(matches!(error, ApprovalDiagnostic::MissingCapture { .. }));
    }

    #[test]
    fn approval_plan_rejects_duplicate_selection() {
        let requested = vec![
            "region_data_table".to_string(),
            "region_data_table".to_string(),
        ];
        let capture_files = vec!["region_data_table.png".to_string()];

        let error = plan_baseline_approval(ApprovalRequest {
            mode: ApprovalMode::DryRun,
            requested_baselines: &requested,
            capture_files: &capture_files,
            facts: VISUAL_CAPTURE_FACTS,
            captures_dir: VISUAL_CAPTURES_DIR,
            baselines_dir: VISUAL_BASELINES_DIR,
        })
        .expect_err("duplicates rejected");

        assert!(matches!(
            error,
            ApprovalDiagnostic::DuplicateBaseline { .. }
        ));
    }

    #[test]
    fn approval_plan_render_lists_exact_paths() {
        let plan = ApprovalPlan {
            mode: ApprovalMode::DryRun,
            updates: vec![BaselineUpdate {
                baseline_name: "validation_panel".to_string(),
                capture_path: "tests/visual/captures/validation_panel.png".to_string(),
                baseline_path: "tests/visual/baselines/validation_panel.png".to_string(),
            }],
        };

        let rendered = render_approval_plan(&plan);

        assert!(rendered.contains("DRY-RUN"));
        assert!(rendered.contains("validation_panel.png"));
        assert!(rendered.contains("tests/visual/baselines/validation_panel.png"));
    }
}
