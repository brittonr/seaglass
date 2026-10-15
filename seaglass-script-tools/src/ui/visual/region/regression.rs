const BASELINES_DIR: &str = "tests/visual/baselines";
const BASELINE_REGION_DATA_TABLE: &str = "region_data_table.png";
const BASELINE_REGION_STATUS_BAR: &str = "region_status_bar.png";
const BASELINE_REGION_TRANSFORMATION_CONTROLS: &str = "region_transformation_controls.png";
const BASELINE_VALIDATION_PANEL: &str = "validation_panel.png";
const SUCCESS_LINE: &str = "ui visual region baseline inventory valid: validation-panel data-table status-bar transformation-controls (browser captures not run)";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Path(#[from] crate::paths::PathError),
    #[error("missing non-empty visual region baseline {path}")]
    MissingBaseline { path: String },
}

pub type Result<T> = std::result::Result<T, Error>;

pub const REQUIRED_BASELINES: &[&str] = &[
    BASELINE_VALIDATION_PANEL,
    BASELINE_REGION_DATA_TABLE,
    BASELINE_REGION_STATUS_BAR,
    BASELINE_REGION_TRANSFORMATION_CONTROLS,
];

pub fn success_line() -> &'static str {
    SUCCESS_LINE
}

pub fn run(repo_root: Option<std::path::PathBuf>) -> Result<()> {
    let repo_root = match repo_root {
        Some(root) => root,
        None => crate::paths::current_repo_root()?,
    };
    validate_required_baselines(&repo_root)?;
    Ok(())
}

fn validate_required_baselines(repo_root: &std::path::Path) -> Result<()> {
    for baseline in REQUIRED_BASELINES {
        let path = repo_root.join(BASELINES_DIR).join(baseline);
        let metadata = std::fs::metadata(&path).map_err(|_| Error::MissingBaseline {
            path: path.display().to_string(),
        })?;
        if metadata.len() == 0 {
            return Err(Error::MissingBaseline {
                path: path.display().to_string(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn rejects_empty_baseline() {
        let temp = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(temp.path().join(super::BASELINES_DIR)).expect("baselines dir");
        for baseline in super::REQUIRED_BASELINES {
            std::fs::write(temp.path().join(super::BASELINES_DIR).join(baseline), b"")
                .expect("write baseline");
        }
        let error =
            super::validate_required_baselines(temp.path()).expect_err("empty baseline rejected");
        assert!(
            error
                .to_string()
                .contains("missing non-empty visual region baseline")
        );
    }

    #[test]
    fn accepts_complete_baseline_fixture() {
        let temp = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(temp.path().join(super::BASELINES_DIR)).expect("baselines dir");
        for baseline in super::REQUIRED_BASELINES {
            std::fs::write(
                temp.path().join(super::BASELINES_DIR).join(baseline),
                b"png",
            )
            .expect("write baseline");
        }
        super::validate_required_baselines(temp.path()).expect("baselines valid");
    }
}
