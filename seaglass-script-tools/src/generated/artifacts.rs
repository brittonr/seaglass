const GENERATED_CONSTANTS_PATHS: &[&str] = &[
    "seaglass-constants/src/generated",
    "seaglass-nickel/tests/golden",
    "seaglass-nickel-codegen/tests/golden",
    "seaglass-web/src/theme.ncl",
    "seaglass-web/src/generated_vars.css",
];
const GENERATED_ARTIFACT_DOC: &str = "docs/generated-artifacts.md";
const ROOT_PUBLIC_CLASSIFICATION_MARKER: &str = "Root public/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedArtifactsReport {
    pub constants_checked: bool,
    pub public_tracked: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum GeneratedArtifactsError {
    #[error("generator command failed: {command}\n{source}")]
    CommandFailed {
        command: &'static str,
        source: crate::command::Error,
    },
    #[error("generated artifact drift after `{command}` ({label}):\n{after}")]
    Drift {
        label: &'static str,
        command: &'static str,
        after: String,
    },
    #[error("tracked public/ files require docs/generated-artifacts.md to classify Root public/")]
    MissingPublicClassification,
    #[error("could not read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
}

pub type Result<T> = std::result::Result<T, GeneratedArtifactsError>;

pub fn check_generated_artifacts(repo_root: &std::path::Path) -> Result<GeneratedArtifactsReport> {
    let constants_before = git_status_for(repo_root, GENERATED_CONSTANTS_PATHS)?;
    run_generate_constants(repo_root)?;
    fail_if_changed(DriftCheck {
        label: "Nickel constants and generated web CSS",
        command: "./scripts/generate_constants.sh",
        before: &constants_before,
        after: &git_status_for(repo_root, GENERATED_CONSTANTS_PATHS)?,
    })?;

    let is_public_tracked = git_path_is_tracked(repo_root, "public")?;
    if is_public_tracked {
        assert_public_classified(repo_root)?;
    }

    Ok(GeneratedArtifactsReport {
        constants_checked: true,
        public_tracked: is_public_tracked,
    })
}

fn run_generate_constants(repo_root: &std::path::Path) -> Result<()> {
    crate::command::Spec::new("bash")
        .arg("./scripts/generate_constants.sh")
        .current_dir(repo_root)
        .env_default("CARGO_TARGET_DIR", "target")
        .env_default("RUSTC_WRAPPER", "")
        .output_limit_bytes(64 * 1024)
        .run()
        .map(|_| ())
        .map_err(|source| GeneratedArtifactsError::CommandFailed {
            command: "./scripts/generate_constants.sh",
            source,
        })
}

fn git_status_for(repo_root: &std::path::Path, paths: &[&str]) -> Result<String> {
    let mut command = crate::command::Spec::new("git")
        .arg("status")
        .arg("--short")
        .arg("--")
        .current_dir(repo_root)
        .output_limit_bytes(64 * 1024);
    for path in paths {
        command = command.arg(*path);
    }
    command.run().map(|output| output.stdout).map_err(|source| {
        GeneratedArtifactsError::CommandFailed {
            command: "git status --short -- <paths>",
            source,
        }
    })
}

fn git_path_is_tracked(repo_root: &std::path::Path, path: &str) -> Result<bool> {
    match crate::command::Spec::new("git")
        .arg("ls-files")
        .arg("--error-unmatch")
        .arg(path)
        .current_dir(repo_root)
        .output_limit_bytes(4 * 1024)
        .run()
    {
        Ok(_) => Ok(true),
        Err(crate::command::Error::Failed { .. }) => Ok(false),
        Err(source) => Err(GeneratedArtifactsError::CommandFailed {
            command: "git ls-files --error-unmatch public",
            source,
        }),
    }
}

fn assert_public_classified(repo_root: &std::path::Path) -> Result<()> {
    let path = repo_root.join(GENERATED_ARTIFACT_DOC);
    let content =
        std::fs::read_to_string(&path).map_err(|source| GeneratedArtifactsError::ReadFile {
            path: path.display().to_string(),
            source,
        })?;
    if has_public_classification(&content) {
        Ok(())
    } else {
        Err(GeneratedArtifactsError::MissingPublicClassification)
    }
}

pub fn has_public_classification(content: &str) -> bool {
    content.contains(ROOT_PUBLIC_CLASSIFICATION_MARKER)
}

pub struct DriftCheck<'a> {
    pub label: &'static str,
    pub command: &'static str,
    pub before: &'a str,
    pub after: &'a str,
}

pub fn fail_if_changed(check: DriftCheck<'_>) -> Result<()> {
    if check.before == check.after {
        Ok(())
    } else {
        Err(GeneratedArtifactsError::Drift {
            label: check.label,
            command: check.command,
            after: check.after.to_string(),
        })
    }
}

pub fn default_generated_artifact_paths() -> Vec<std::path::PathBuf> {
    GENERATED_CONSTANTS_PATHS
        .iter()
        .map(std::path::PathBuf::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_matching_status_snapshots() {
        let result = fail_if_changed(DriftCheck {
            label: "label",
            command: "command",
            before: "",
            after: "",
        });

        assert!(result.is_ok());
    }

    #[test]
    fn reports_status_drift_with_command_and_label() {
        let error = fail_if_changed(DriftCheck {
            label: "Nickel constants and generated web CSS",
            command: "./scripts/generate_constants.sh",
            before: "",
            after: " M seaglass-web/src/generated_vars.css\n",
        })
        .expect_err("drift");
        let message = error.to_string();

        assert!(message.contains("generated artifact drift"));
        assert!(message.contains("./scripts/generate_constants.sh"));
        assert!(message.contains("seaglass-web/src/generated_vars.css"));
    }

    #[test]
    fn validates_public_classification_marker() {
        assert!(has_public_classification("| Root public/ | n/a | absent |"));
        assert!(!has_public_classification("| public/ | n/a | absent |"));
    }

    #[test]
    fn exposes_all_default_generated_artifact_paths() {
        let paths = default_generated_artifact_paths();

        assert!(paths.contains(&std::path::PathBuf::from(
            "seaglass-constants/src/generated"
        )));
        assert!(paths.contains(&std::path::PathBuf::from(
            "seaglass-web/src/generated_vars.css"
        )));
        assert!(!paths.contains(&std::path::PathBuf::from("build-plan.json")));
    }
}
