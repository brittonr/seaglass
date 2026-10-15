pub(super) fn read_existing_summary(
    path: &std::path::Path,
) -> super::model::Result<super::model::Summary> {
    if !path.exists() {
        return Err(super::model::Error::MissingSummary);
    }
    read_json::<super::model::Summary>(path)
}

pub(super) fn write_valid_evidence(evidence_dir: &std::path::Path) -> super::model::Result<()> {
    let artifacts_dir = evidence_dir.join("artifacts");
    std::fs::create_dir_all(&artifacts_dir).map_err(|source| super::model::Error::CreateDir {
        path: artifacts_dir,
        source,
    })?;
    for (artifact, content) in [
        (super::model::REQUIRED_ARTIFACTS[0], "systemd default.target active\n"),
        (super::model::REQUIRED_ARTIFACTS[1], "HTTP GET / 200\n"),
        (super::model::REQUIRED_ARTIFACTS[2], "<html><body>Seaglass</body></html>\n"),
    ] {
        write_file(&evidence_dir.join(artifact), content)?;
    }
    let summary = valid_summary_fixture();
    let summary_json = summary_json(&summary)?;
    write_file(
        &evidence_dir.join(super::model::SUMMARY_FILE),
        &summary_json,
    )
}

pub(super) fn write_file(path: &std::path::Path, content: &str) -> super::model::Result<()> {
    std::fs::write(path, content).map_err(|source| super::model::Error::WriteFile {
        path: path.to_path_buf(),
        source,
    })
}

pub(super) fn remove_existing_path(path: &std::path::Path) -> super::model::Result<()> {
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(source) => return Err(read_metadata_error(path, source)),
    };
    if metadata.is_dir() {
        remove_existing_dir(path)
    } else {
        remove_existing_file(path)
    }
}

pub(super) fn summary_json(summary: &super::model::Summary) -> super::model::Result<String> {
    serde_json::to_string(summary).map_err(|source| super::model::Error::SerializeJson { source })
}

pub(super) fn valid_summary_fixture() -> super::model::Summary {
    super::model::Summary {
        ok: true,
        targets: vec![super::model::Target {
            name: super::model::VALID_TARGET_NAME.to_owned(),
            vm_booted: true,
            app_ready: true,
            artifacts: super::model::REQUIRED_ARTIFACTS
                .iter()
                .map(|artifact| (*artifact).to_owned())
                .collect(),
        }],
    }
}

fn read_json<T: for<'de> serde::Deserialize<'de>>(
    path: &std::path::Path,
) -> super::model::Result<T> {
    let text = std::fs::read_to_string(path).map_err(|source| super::model::Error::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| super::model::Error::ParseJson {
        path: path.to_path_buf(),
        source,
    })
}

fn read_metadata_error(path: &std::path::Path, source: std::io::Error) -> super::model::Error {
    super::model::Error::ReadMetadata {
        path: path.to_path_buf(),
        source,
    }
}

fn remove_existing_dir(path: &std::path::Path) -> super::model::Result<()> {
    std::fs::remove_dir_all(path).map_err(|source| super::model::Error::RemoveDir {
        path: path.to_path_buf(),
        source,
    })
}

fn remove_existing_file(path: &std::path::Path) -> super::model::Result<()> {
    std::fs::remove_file(path).map_err(|source| super::model::Error::RemoveFile {
        path: path.to_path_buf(),
        source,
    })
}

pub(super) struct TempEvidence {
    path: std::path::PathBuf,
}

impl TempEvidence {
    pub(super) fn create(
        temp_root: &std::path::Path,
        prefix: &str,
        process_id: u32,
    ) -> super::model::Result<Self> {
        debug_assert!(!prefix.is_empty());
        debug_assert!(temp_root.components().next().is_some());

        let path = temp_evidence_path(temp_root, prefix, process_id);
        remove_existing_path(&path)?;
        std::fs::create_dir_all(&path).map_err(|source| super::model::Error::CreateDir {
            path: path.clone(),
            source,
        })?;
        Ok(Self { path })
    }

    pub(super) fn path(&self) -> &std::path::Path {
        &self.path
    }
}

fn temp_evidence_path(
    temp_root: &std::path::Path,
    prefix: &str,
    process_id: u32,
) -> std::path::PathBuf {
    temp_root.join(format!("{prefix}-{process_id}"))
}

impl Drop for TempEvidence {
    fn drop(&mut self) {
        if !self.path.exists() {
            return;
        }
        match std::fs::remove_dir_all(&self.path) {
            Ok(()) | Err(_) => {}
        }
    }
}
