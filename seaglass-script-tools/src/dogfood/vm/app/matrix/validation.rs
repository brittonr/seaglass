pub(super) fn validate_summary_content(
    summary: &super::model::Summary,
) -> super::model::Result<usize> {
    debug_assert!(!super::model::REQUIRED_TARGET_FLAGS.is_empty());

    if !summary.ok {
        return Err(super::model::Error::SummaryNotOk);
    }
    if summary.targets.is_empty() {
        return Err(super::model::Error::MissingTargets);
    }
    for target in &summary.targets {
        validate_target_content(target)?;
    }
    Ok(summary.targets.len())
}

pub(super) fn validate_summary_artifacts(
    evidence_dir: &std::path::Path,
    summary: &super::model::Summary,
) -> super::model::Result<()> {
    debug_assert!(!summary.targets.is_empty());
    debug_assert!(evidence_dir.components().next().is_some());

    for target in &summary.targets {
        validate_target_artifacts(evidence_dir, target)?;
    }
    Ok(())
}

fn validate_target_content(target: &super::model::Target) -> super::model::Result<()> {
    validate_target_name(target)?;
    validate_target_flags(target)?;
    validate_artifact_list(target)
}

fn validate_target_name(target: &super::model::Target) -> super::model::Result<()> {
    if target.name.is_empty() {
        Err(super::model::Error::TargetMissingName)
    } else if target.name != super::model::VALID_TARGET_NAME {
        Err(super::model::Error::TargetUnexpectedName {
            expected: super::model::VALID_TARGET_NAME,
            actual: target.name.clone(),
        })
    } else {
        Ok(())
    }
}

fn validate_target_flags(target: &super::model::Target) -> super::model::Result<()> {
    debug_assert!(!target.name.is_empty());
    debug_assert!(!super::model::REQUIRED_TARGET_FLAGS.is_empty());

    for field in super::model::REQUIRED_TARGET_FLAGS {
        require_true(&target.name, *field, field.value(target))?;
    }
    Ok(())
}

fn require_true(
    name: &str,
    field: super::model::TargetFlag,
    value: bool,
) -> super::model::Result<()> {
    if value {
        Ok(())
    } else {
        Err(super::model::Error::TargetMissingTrue {
            name: name.to_owned(),
            field: field.label(),
        })
    }
}


fn validate_artifact_list(target: &super::model::Target) -> super::model::Result<()> {
    if target.artifacts.is_empty() {
        return Err(super::model::Error::TargetMissingArtifacts {
            name: target.name.clone(),
        });
    }
    for &artifact in super::model::REQUIRED_ARTIFACTS {
        if !target.artifacts.iter().any(|listed| listed.as_str() == artifact) {
            return Err(super::model::Error::TargetMissingRequiredArtifact {
                name: target.name.clone(),
                artifact,
            });
        }
    }
    Ok(())
}

fn validate_target_artifacts(
    evidence_dir: &std::path::Path,
    target: &super::model::Target,
) -> super::model::Result<()> {
    debug_assert!(!target.name.is_empty());
    debug_assert!(!target.artifacts.is_empty());

    for artifact in &target.artifacts {
        validate_artifact(super::model::ArtifactCheck {
            evidence_dir,
            target_name: &target.name,
            artifact,
        })?;
    }
    Ok(())
}

fn validate_artifact(check: super::model::ArtifactCheck<'_>) -> super::model::Result<()> {
    debug_assert!(!check.target_name.is_empty());
    debug_assert!(!check.artifact.is_empty());

    let path = check.evidence_dir.join(check.artifact);
    let metadata = std::fs::metadata(&path).map_err(|_| missing_artifact(check))?;
    if metadata.is_file() && metadata.len() > super::model::EMPTY_FILE_BYTES {
        Ok(())
    } else {
        Err(missing_artifact(check))
    }
}

fn missing_artifact(check: super::model::ArtifactCheck<'_>) -> super::model::Error {
    super::model::Error::MissingArtifact {
        name: check.target_name.to_owned(),
        artifact: std::path::PathBuf::from(check.artifact),
    }
}
