const WORKSPACE_FLAG: &str = "--workspace";
const ALL_TARGETS_FLAG: &str = "--all-targets";
const ALL_FEATURES_FLAG: &str = "--all-features";
const DEFAULT_SET_NAME: &str = "native-default";
const ALL_FEATURES_SET_NAME: &str = "native-all-features";
const DENY_LEVEL: &str = "deny";

pub const OCTET_LINT_CATALOG: &[&str] = &[
    "compound_assertion",
    "function_length",
    "acronym_style",
    "numeric_units",
    "magic_number",
    "excessive_file_length",
    "module_file_count",
    "underscore_in_module_filename",
    "non_trait_imports",
    "renamed_imports",
    "path_segment_repetition",
    "unbounded_loop",
    "compound_condition",
    "verified_purity",
    "unjustified_allow",
    "nested_conditionals",
    "assertion_density",
    "multi_lock_ordering",
    "explicit_defaults",
    "unbounded_channel",
    "unbounded_collection_growth",
    "sentinel_fallback",
    "usize_in_public_api",
    "borrowed_argument_types",
    "deref_polymorphism",
    "clone_then_borrow",
    "too_many_parameters",
    "negated_predicate",
    "bool_naming",
    "ignored_result",
    "drop_must_use",
    "fallible_int_fallback",
    "unchecked_narrowing",
    "unchecked_division",
    "contradictory_time",
    "ambient_clock",
    "catch_all_on_enum",
    "platform_dependent_cast",
    "float_for_currency",
    "ambiguous_params",
    "raw_arithmetic_overflow",
    "no_unwrap",
    "no_panic",
    "public_unsafe_api",
    "no_todo",
    "unjustified_no_todo_allow",
    "no_recursion",
    "foreign_enum_catch_all",
    "fragile_exhaustive_enum_match",
    "state_machine_exhaustiveness",
    "defaulting_trait_method",
    "allocation_in_loop",
    "fat_trait",
    "concrete_construction_in_core",
    "type_accumulation",
    "primitive_domain_alias",
    "raw_domain_value",
    "newtype_invariant_bypass",
    "ambient_env",
    "ambient_random",
    "global_state_in_core",
    "impure_call_in_core",
    "interior_mutability_in_core",
    "logging_in_core",
    "missing_const_fn",
    "mutating_input_in_pure",
    "nondeterministic_output",
    "pure_attr_contract",
    "resource_return_from_core",
    "spawn_in_core",
    "zero_alloc_attr_contract",
    "ignored_join_handle",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSpec {
    pub name: String,
    pub scope: Vec<String>,
    pub cargo_check_args: Vec<String>,
}

impl LaunchSpec {
    #[must_use]
    pub fn command_args(&self) -> Vec<String> {
        let mut args = self.scope.clone();
        args.push("--".to_string());
        args.extend(self.cargo_check_args.clone());
        args
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintSetting {
    pub name: String,
    pub level: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BroadAllowance {
    pub path: String,
    pub scope: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyFacts {
    pub metadata_scope: Vec<String>,
    pub metadata_cargo_check_args: Vec<String>,
    pub disabled_lints: Vec<String>,
    pub lint_settings: Vec<LintSetting>,
    pub warning_budget: Option<String>,
    pub finding_baseline: Option<String>,
    pub broad_allowances: Vec<BroadAllowance>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingCode {
    ReducedMetadataScope,
    DisabledLint,
    NonDenyLint,
    WarningBudget,
    FindingBaseline,
    BroadAllowance,
}

impl FindingCode {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReducedMetadataScope => "reduced-metadata-scope",
            Self::DisabledLint => "disabled-lint",
            Self::NonDenyLint => "non-deny-lint",
            Self::WarningBudget => "warning-budget",
            Self::FindingBaseline => "finding-baseline",
            Self::BroadAllowance => "broad-allowance",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyFinding {
    pub code: FindingCode,
    pub setting: String,
    pub message: String,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyOutcome {
    pub valid: bool,
    pub findings: Vec<PolicyFinding>,
}

#[must_use]
pub fn canonical_launch_plan() -> Vec<LaunchSpec> {
    vec![expected_default_launch(), expected_all_features_launch()]
}

#[must_use]
pub fn canonical_metadata_scope() -> Vec<String> {
    vec![WORKSPACE_FLAG.to_string()]
}

#[must_use]
pub fn canonical_metadata_cargo_check_args() -> Vec<String> {
    vec![ALL_TARGETS_FLAG.to_string(), ALL_FEATURES_FLAG.to_string()]
}

pub fn configured_facts(
    manifest: &str,
    dylint_config: &str,
    broad_allowances: Vec<BroadAllowance>,
) -> Result<PolicyFacts, String> {
    Ok(PolicyFacts {
        metadata_scope: required_array(manifest, "default_scope")?,
        metadata_cargo_check_args: required_array(manifest, "cargo_check_args")?,
        disabled_lints: optional_array(dylint_config, "disabled_lints"),
        lint_settings: lint_settings(dylint_config),
        warning_budget: configured_setting(manifest, dylint_config, "warning_budget")
            .or_else(|| configured_setting(manifest, dylint_config, "max_findings")),
        finding_baseline: configured_setting(manifest, dylint_config, "finding_baseline"),
        broad_allowances,
    })
}

#[must_use]
pub fn crate_or_file_allowance(path: &str, source: &str) -> Option<BroadAllowance> {
    let has_inner_allowance = has_inner_tiger_style_allowance(source);
    has_inner_allowance.then(|| BroadAllowance {
        path: path.to_string(),
        scope: "crate-level or file-wide".to_string(),
    })
}

#[must_use]
pub fn evaluate(facts: &PolicyFacts) -> PolicyOutcome {
    let mut findings = Vec::new();
    check_metadata_scope(facts, &mut findings);
    check_lint_policy(facts, &mut findings);
    check_acceptance_mechanisms(facts, &mut findings);
    check_broad_allowances(&facts.broad_allowances, &mut findings);

    PolicyOutcome {
        valid: findings.is_empty(),
        findings,
    }
}

fn has_inner_tiger_style_allowance(source: &str) -> bool {
    let mut in_inner_attribute = false;
    let mut contains_allowance = false;
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#![") {
            in_inner_attribute = true;
            contains_allowance = false;
        }
        if !in_inner_attribute {
            continue;
        }
        contains_allowance |= trimmed.contains("allow(tigerstyle::");
        if trimmed.ends_with(']') {
            if contains_allowance {
                return true;
            }
            in_inner_attribute = false;
        }
    }
    in_inner_attribute && contains_allowance
}

fn required_array(source: &str, key: &str) -> Result<Vec<String>, String> {
    let values = optional_array(source, key);
    if values.is_empty() {
        return Err(format!("missing or empty `{key}` array"));
    }
    Ok(values)
}

fn optional_array(source: &str, key: &str) -> Vec<String> {
    let Some(value) = assignment_value(source, key) else {
        return Vec::new();
    };
    quoted_values(&value)
}

fn configured_setting(manifest: &str, dylint_config: &str, key: &str) -> Option<String> {
    [manifest, dylint_config].into_iter().find_map(|source| {
        source.lines().find_map(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                return None;
            }
            let (name, value) = trimmed.split_once('=')?;
            (name.trim() == key).then(|| value.trim().to_string())
        })
    })
}

fn assignment_value(source: &str, key: &str) -> Option<String> {
    let mut value = String::new();
    let mut collecting = false;
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        if !collecting {
            let Some((observed_key, observed_value)) = trimmed.split_once('=') else {
                continue;
            };
            if observed_key.trim() != key {
                continue;
            }
            collecting = true;
            value.push_str(observed_value.trim());
        } else {
            value.push(' ');
            value.push_str(trimmed);
        }
        if value.contains(']') {
            return Some(value);
        }
    }
    collecting.then_some(value)
}

fn quoted_values(value: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut remaining = value;
    while let Some(start) = remaining.find('"') {
        let after_start = &remaining[start + 1..];
        let Some(end) = after_start.find('"') else {
            break;
        };
        values.push(after_start[..end].to_string());
        remaining = &after_start[end + 1..];
    }
    values
}

fn lint_settings(source: &str) -> Vec<LintSetting> {
    let mut settings = Vec::new();
    let mut in_lint_levels = false;
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_lint_levels = trimmed == "[octet.lint_levels]";
            continue;
        }
        if !in_lint_levels || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((name, value)) = trimmed.split_once('=') else {
            continue;
        };
        settings.push(LintSetting {
            name: name.trim().to_string(),
            level: value.trim().trim_matches('"').to_string(),
        });
    }
    settings
}

fn expected_default_launch() -> LaunchSpec {
    LaunchSpec {
        name: DEFAULT_SET_NAME.to_string(),
        scope: vec![WORKSPACE_FLAG.to_string()],
        cargo_check_args: vec![ALL_TARGETS_FLAG.to_string()],
    }
}

fn expected_all_features_launch() -> LaunchSpec {
    LaunchSpec {
        name: ALL_FEATURES_SET_NAME.to_string(),
        scope: vec![WORKSPACE_FLAG.to_string()],
        cargo_check_args: vec![ALL_TARGETS_FLAG.to_string(), ALL_FEATURES_FLAG.to_string()],
    }
}

fn check_metadata_scope(facts: &PolicyFacts, findings: &mut Vec<PolicyFinding>) {
    let expected_scope = canonical_metadata_scope();
    let expected_args = canonical_metadata_cargo_check_args();
    if facts.metadata_scope != expected_scope || facts.metadata_cargo_check_args != expected_args {
        findings.push(PolicyFinding {
            code: FindingCode::ReducedMetadataScope,
            setting: "workspace.metadata.octet".to_string(),
            message: format!(
                "default Octet metadata is scope={:?}, cargo_check_args={:?}; expected workspace all-targets all-features",
                facts.metadata_scope, facts.metadata_cargo_check_args
            ),
            action: "set default_scope to [\"--workspace\"] and cargo_check_args to [\"--all-targets\", \"--all-features\"]"
                .to_string(),
        });
    }
}


fn check_lint_policy(facts: &PolicyFacts, findings: &mut Vec<PolicyFinding>) {
    for lint in &facts.disabled_lints {
        findings.push(PolicyFinding {
            code: FindingCode::DisabledLint,
            setting: lint.clone(),
            message: format!("Octet lint `{lint}` is disabled"),
            action: format!("remove `{lint}` from octet.disabled_lints"),
        });
    }
    for lint in OCTET_LINT_CATALOG {
        let observed = facts
            .lint_settings
            .iter()
            .find(|setting| setting.name == *lint)
            .map(|setting| setting.level.as_str());
        if observed != Some(DENY_LEVEL) {
            let level = observed.unwrap_or("<missing>");
            findings.push(PolicyFinding {
                code: FindingCode::NonDenyLint,
                setting: (*lint).to_string(),
                message: format!("Octet lint `{lint}` is `{level}`, expected `deny`"),
                action: format!("set {lint} = \"deny\" in [octet.lint_levels]"),
            });
        }
    }
}

fn check_acceptance_mechanisms(facts: &PolicyFacts, findings: &mut Vec<PolicyFinding>) {
    if let Some(budget) = &facts.warning_budget {
        findings.push(PolicyFinding {
            code: FindingCode::WarningBudget,
            setting: budget.clone(),
            message: format!("Octet warning budget `{budget}` accepts existing findings"),
            action: "remove the warning budget and remediate every first-party finding".to_string(),
        });
    }
    if let Some(baseline) = &facts.finding_baseline {
        findings.push(PolicyFinding {
            code: FindingCode::FindingBaseline,
            setting: baseline.clone(),
            message: format!("Octet finding baseline `{baseline}` accepts existing findings"),
            action: "remove the finding baseline from the official gate".to_string(),
        });
    }
}

fn check_broad_allowances(allowances: &[BroadAllowance], findings: &mut Vec<PolicyFinding>) {
    for allowance in allowances {
        findings.push(PolicyFinding {
            code: FindingCode::BroadAllowance,
            setting: allowance.path.clone(),
            message: format!(
                "{} contains a {} Tiger Style allowance",
                allowance.path, allowance.scope
            ),
            action:
                "remediate the source or move one exact, reasoned exception to the smallest item"
                    .to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_facts() -> PolicyFacts {
        PolicyFacts {
            metadata_scope: canonical_metadata_scope(),
            metadata_cargo_check_args: canonical_metadata_cargo_check_args(),
            disabled_lints: Vec::new(),
            lint_settings: OCTET_LINT_CATALOG
                .iter()
                .map(|lint| LintSetting {
                    name: (*lint).to_string(),
                    level: DENY_LEVEL.to_string(),
                })
                .collect(),
            warning_budget: None,
            finding_baseline: None,
            broad_allowances: Vec::new(),
        }
    }

    #[test]
    fn unchanged_deny_all_policy_passes() {
        let outcome = evaluate(&valid_facts());

        assert!(outcome.valid);
        assert!(outcome.findings.is_empty());
    }

    #[test]
    fn disabled_lint_fails_with_action() {
        let mut facts = valid_facts();
        facts.disabled_lints.push("no_panic".to_string());

        assert_actionable_finding(&evaluate(&facts), FindingCode::DisabledLint, "no_panic");
    }

    #[test]
    fn warning_lint_level_fails_with_action() {
        let mut facts = valid_facts();
        facts.lint_settings[0].level = "warn".to_string();

        assert_actionable_finding(
            &evaluate(&facts),
            FindingCode::NonDenyLint,
            "compound_assertion",
        );
    }

    #[test]
    fn missing_lint_level_fails_with_action() {
        let mut facts = valid_facts();
        facts
            .lint_settings
            .retain(|setting| setting.name != "ignored_join_handle");

        assert_actionable_finding(
            &evaluate(&facts),
            FindingCode::NonDenyLint,
            "ignored_join_handle",
        );
    }

    #[test]
    fn warning_budget_fails_with_action() {
        let mut facts = valid_facts();
        facts.warning_budget = Some("120 findings".to_string());

        assert_actionable_finding(
            &evaluate(&facts),
            FindingCode::WarningBudget,
            "120 findings",
        );
    }

    #[test]
    fn finding_baseline_fails_with_action() {
        let mut facts = valid_facts();
        facts.finding_baseline = Some("octet-baseline.json".to_string());

        assert_actionable_finding(
            &evaluate(&facts),
            FindingCode::FindingBaseline,
            "octet-baseline.json",
        );
    }

    #[test]
    fn configured_acceptance_mechanisms_are_rejected() {
        let manifest =
            "default_scope = [\"--workspace\"]\ncargo_check_args = [\"--all-targets\", \"--all-features\"]\n";
        let config = "[octet]\nwarning_budget = 2\nfinding_baseline = \"accepted.json\"\n";
        let facts = configured_facts(manifest, config, Vec::new()).expect("valid metadata");

        assert_actionable_finding(&evaluate(&facts), FindingCode::WarningBudget, "2");
        assert_actionable_finding(
            &evaluate(&facts),
            FindingCode::FindingBaseline,
            "\"accepted.json\"",
        );
    }

    #[test]
    fn reduced_metadata_scope_fails_with_action() {
        let mut facts = valid_facts();
        facts.metadata_scope = vec!["-p".to_string(), "seaglass-constants".to_string()];

        assert_actionable_finding(
            &evaluate(&facts),
            FindingCode::ReducedMetadataScope,
            "workspace.metadata.octet",
        );
    }

    #[test]
    fn multiline_inner_allowance_is_broad_but_item_allowance_is_not() {
        let broad = "#![cfg_attr(\n    dylint,\n    allow(tigerstyle::magic_number, reason = \"broad\")\n)]\n";
        let item = "#[cfg_attr(\n    dylint,\n    allow(tigerstyle::magic_number, reason = \"item\")\n)]\nfn checked() {}\n";

        assert!(crate_or_file_allowance("src/lib.rs", broad).is_some());
        assert!(crate_or_file_allowance("src/lib.rs", item).is_none());
    }

    #[test]
    fn broad_allowance_fails_with_path_and_action() {
        let mut facts = valid_facts();
        facts.broad_allowances.push(BroadAllowance {
            path: "seaglass-core/src/lib.rs".to_string(),
            scope: "crate-level".to_string(),
        });

        assert_actionable_finding(
            &evaluate(&facts),
            FindingCode::BroadAllowance,
            "seaglass-core/src/lib.rs",
        );
    }

    fn assert_actionable_finding(outcome: &PolicyOutcome, code: FindingCode, setting: &str) {
        assert!(!outcome.valid);
        let finding = outcome
            .findings
            .iter()
            .find(|finding| finding.code == code && finding.setting == setting)
            .expect("expected policy finding");
        assert!(!finding.message.is_empty());
        assert!(!finding.action.is_empty());
    }
}
