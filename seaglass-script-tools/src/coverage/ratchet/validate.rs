pub(super) fn metadata(
    repo_root: &std::path::Path,
    texts: &super::policy::Texts,
) -> super::Result<super::Thresholds> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!texts.policy.is_empty());
    debug_assert!(!texts.harness.is_empty());
    debug_assert!(!texts.harness_doc.is_empty());
    debug_assert!(!texts.script.is_empty());
    debug_assert!(!texts.bin.is_empty());

    require_policy_tokens(&texts.policy)?;
    require_tokens(DocRequirements {
        artifact_path: super::FULL_HARNESS_PATH,
        artifact_text: &texts.harness,
        required_tokens: super::REQUIRED_HARNESS_TOKENS,
    })?;
    require_tokens(DocRequirements {
        artifact_path: super::FULL_HARNESS_DOC_PATH,
        artifact_text: &texts.harness_doc,
        required_tokens: super::REQUIRED_HARNESS_DOC_TOKENS,
    })?;
    require_script_executable(repo_root)?;
    let thresholds = super::policy::thresholds(&texts.policy)?;
    threshold_range(thresholds)?;
    Ok(thresholds)
}

pub(super) fn observed_against_thresholds(
    observed: super::Observed,
    thresholds: super::Thresholds,
) -> super::Result<()> {
    debug_assert!(observed.lines_percent >= super::PERCENT_MINIMUM);
    debug_assert!(thresholds.lines_percent >= super::PERCENT_MINIMUM);

    require_metric_percent(MetricCheck {
        metric_name: "lines",
        observed_percent: observed.lines_percent,
        required_percent: thresholds.lines_percent,
    })?;
    require_metric_percent(MetricCheck {
        metric_name: "functions",
        observed_percent: observed.functions_percent,
        required_percent: thresholds.functions_percent,
    })?;
    require_metric_percent(MetricCheck {
        metric_name: "regions",
        observed_percent: observed.regions_percent,
        required_percent: thresholds.regions_percent,
    })
}

fn require_policy_tokens(policy_text: &str) -> super::Result<()> {
    debug_assert!(!policy_text.is_empty());

    for token in super::REQUIRED_POLICY_TOKENS {
        if !policy_text.contains(token) {
            return Err(super::Error::MissingPolicyToken { token });
        }
    }
    Ok(())
}

struct DocRequirements<'a> {
    artifact_path: &'static str,
    artifact_text: &'a str,
    required_tokens: &'static [&'static str],
}

fn require_tokens(requirements: DocRequirements<'_>) -> super::Result<()> {
    debug_assert!(!requirements.artifact_path.is_empty());
    debug_assert!(!requirements.artifact_text.is_empty());
    debug_assert!(!requirements.required_tokens.is_empty());

    for token in requirements.required_tokens {
        if !requirements.artifact_text.contains(token) {
            return Err(super::Error::MissingDocToken {
                path: requirements.artifact_path,
                token,
            });
        }
    }
    Ok(())
}

fn require_script_executable(repo_root: &std::path::Path) -> super::Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());

    let metadata =
        std::fs::metadata(repo_root.join(super::CHECK_SCRIPT_PATH)).map_err(|source| {
            super::Error::ReadFile {
                path: super::CHECK_SCRIPT_PATH.to_string(),
                source,
            }
        })?;
    let mode = std::os::unix::fs::PermissionsExt::mode(&metadata.permissions());
    if mode & super::EXECUTE_PERMISSION_MASK == 0 {
        return Err(super::Error::ScriptNotExecutable {
            path: super::CHECK_SCRIPT_PATH,
        });
    }
    Ok(())
}

fn threshold_range(thresholds: super::Thresholds) -> super::Result<()> {
    threshold_value(super::LINE_THRESHOLD_FIELD, thresholds.lines_percent)?;
    threshold_value(
        super::FUNCTION_THRESHOLD_FIELD,
        thresholds.functions_percent,
    )?;
    threshold_value(super::REGION_THRESHOLD_FIELD, thresholds.regions_percent)
}

fn threshold_value(field: &'static str, value: f64) -> super::Result<()> {
    debug_assert!(!field.is_empty());

    if !(super::PERCENT_MINIMUM..=super::PERCENT_MAXIMUM).contains(&value) {
        return Err(super::Error::ThresholdOutOfRange { field, value });
    }
    Ok(())
}

struct MetricCheck {
    metric_name: &'static str,
    observed_percent: f64,
    required_percent: f64,
}

fn require_metric_percent(check: MetricCheck) -> super::Result<()> {
    debug_assert!(!check.metric_name.is_empty());
    debug_assert!(check.required_percent >= super::PERCENT_MINIMUM);

    if check.observed_percent < check.required_percent {
        return Err(super::Error::BelowThreshold {
            metric: check.metric_name,
            observed: check.observed_percent,
            required: check.required_percent,
        });
    }
    Ok(())
}
