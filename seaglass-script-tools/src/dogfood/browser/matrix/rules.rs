use super::*;

struct FieldCheck<'a> {
    name: &'a str,
    field: &'static str,
    actual: &'a str,
    expected: &'a str,
}

pub(super) fn validate_config(config: &ReadinessConfig) -> Result<()> {
    debug_assert!(!CONFIG_PATH.is_empty());
    debug_assert!(!SUMMARY_FILE.is_empty());

    let configured: std::collections::BTreeSet<&str> = config
        .configured_targets
        .iter()
        .map(|target| target.name.as_str())
        .collect();
    if !configured.contains("desktop-omp-1280x800") {
        return Err(Error::MissingPrimaryTarget);
    }
    for (rule, enabled) in [
        (
            "only_configured_targets_may_pass",
            config.support_rules.only_configured_targets_may_pass,
        ),
        (
            "missing_evidence_fails_closed",
            config.support_rules.missing_evidence_fails_closed,
        ),
        (
            "partial_target_failure_fails_profile",
            config.support_rules.partial_target_failure_fails_profile,
        ),
        (
            "unlisted_browsers_and_devices_remain_unclaimed",
            config
                .support_rules
                .unlisted_browsers_and_devices_remain_unclaimed,
        ),
    ] {
        if !enabled {
            return Err(Error::SupportRule { rule });
        }
    }
    Ok(())
}

pub(super) fn validate_summary(
    evidence_dir: &std::path::Path,
    config: &ReadinessConfig,
    summary: &Summary,
) -> Result<Vec<String>> {
    debug_assert!(!evidence_dir.as_os_str().is_empty());
    debug_assert!(!SUMMARY_FILE.is_empty());

    if !summary.ok {
        return Err(Error::SummaryNotOk);
    }
    if summary.targets.is_empty() {
        return Err(Error::MissingTargets);
    }

    let configured = config
        .configured_targets
        .iter()
        .map(|target| (target.name.as_str(), target))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut seen = std::collections::BTreeSet::new();

    for target in &summary.targets {
        if target.name.is_empty() {
            return Err(Error::TargetMissingName);
        }
        let expected =
            configured
                .get(target.name.as_str())
                .ok_or_else(|| Error::UnsupportedTarget {
                    name: target.name.clone(),
                })?;
        seen.insert(target.name.clone());
        validate_field(FieldCheck {
            name: &target.name,
            field: "browser",
            actual: &target.browser,
            expected: &expected.browser,
        })?;
        validate_field(FieldCheck {
            name: &target.name,
            field: "device",
            actual: &target.device,
            expected: &expected.device,
        })?;
        validate_field(FieldCheck {
            name: &target.name,
            field: "viewport",
            actual: &target.viewport,
            expected: &expected.viewport,
        })?;
        if target.visual_editor != "passed" {
            return Err(Error::VisualEditorNotPassed {
                name: target.name.clone(),
            });
        }
        validate_artifacts(evidence_dir, expected, target)?;
        validate_dom(evidence_dir, target)?;
    }

    let missing = configured
        .keys()
        .copied()
        .filter(|name| !seen.contains(*name))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(Error::MissingConfiguredTargets {
            targets: missing.join(", "),
        });
    }

    Ok(seen.into_iter().collect())
}

fn validate_field(check: FieldCheck<'_>) -> Result<()> {
    if check.actual.is_empty() {
        return Err(Error::TargetMissingField {
            name: check.name.to_owned(),
            field: check.field,
        });
    }
    if check.actual != check.expected {
        return Err(Error::TargetFieldMismatch {
            name: check.name.to_owned(),
            field: check.field,
        });
    }
    Ok(())
}

fn validate_artifacts(
    evidence_dir: &std::path::Path,
    expected: &ConfiguredTarget,
    target: &SummaryTarget,
) -> Result<()> {
    debug_assert!(!evidence_dir.as_os_str().is_empty());
    debug_assert!(!expected.name.is_empty());

    for artifact_key in &expected.required_artifacts {
        let artifact = match artifact_key.as_str() {
            "dom_artifact" => &target.dom_artifact,
            "screenshot_artifact" => &target.screenshot_artifact,
            "log_artifact" => &target.log_artifact,
            _ => "",
        };
        if artifact.is_empty() {
            return Err(Error::TargetMissingArtifactRef {
                name: target.name.clone(),
                artifact_key: artifact_key.clone(),
            });
        }
        let path = evidence_dir.join(artifact);
        let metadata = std::fs::metadata(&path).map_err(|_| Error::MissingArtifact {
            name: target.name.clone(),
            artifact: std::path::PathBuf::from(artifact),
        })?;
        if metadata.len() == 0 {
            return Err(Error::MissingArtifact {
                name: target.name.clone(),
                artifact: std::path::PathBuf::from(artifact),
            });
        }
    }
    Ok(())
}

fn validate_dom(evidence_dir: &std::path::Path, target: &SummaryTarget) -> Result<()> {
    let dom_path = evidence_dir.join(&target.dom_artifact);
    let dom_text = io::read_text(&dom_path)?;
    for marker in ["Err 404", "not currently serving a web app"] {
        if dom_text.contains(marker) {
            return Err(Error::PlaceholderDom {
                name: target.name.clone(),
                marker,
            });
        }
    }
    if !dom_text.contains("data-seaglass-ready") && !dom_text.to_lowercase().contains("dock") {
        return Err(Error::NonSeaglassDom {
            name: target.name.clone(),
        });
    }
    Ok(())
}
