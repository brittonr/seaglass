const CHECK_SUMMARY_NAME: &str = "check-summary.json";
const SUMMARY_NEWLINE: &str = "\n";

pub(super) fn reset_out_dir(out_dir: &std::path::Path) -> super::Result<()> {
    if out_dir.exists() {
        std::fs::remove_dir_all(out_dir).map_err(|source| super::Error::RemoveDir {
            path: out_dir.display().to_string(),
            source,
        })?;
    }
    std::fs::create_dir_all(out_dir).map_err(|source| super::Error::CreateDir {
        path: out_dir.display().to_string(),
        source,
    })
}

pub(super) fn write_check_summary(out_dir: &std::path::Path) -> super::Result<std::path::PathBuf> {
    debug_assert!(out_dir.components().next().is_some());
    debug_assert!(!CHECK_SUMMARY_NAME.is_empty());

    let path = out_dir.join(CHECK_SUMMARY_NAME);
    let summary = serde_json::json!({
        "status": "pass",
        "scope": "bounded deterministic synthetic input generation only; not production/SLA/full SQL solving",
        "schema": out_dir.join(super::SCHEMA_FILE_NAME).display().to_string(),
        "valid_csv": out_dir.join(super::VALID_A_CSV_NAME).display().to_string(),
        "edge_csv": out_dir.join(super::EDGE_CSV_NAME).display().to_string(),
        "invalid_csv": out_dir.join(super::INVALID_CSV_NAME).display().to_string(),
        "summary_json": out_dir.join(super::VALID_SUMMARY_A_NAME).display().to_string(),
        "bad_format_log": out_dir.join(super::cli::BAD_FORMAT_LOG_NAME).display().to_string(),
    });
    let mut text =
        serde_json::to_string_pretty(&summary).map_err(|source| super::Error::SerializeJson {
            path: path.display().to_string(),
            source,
        })?;
    text.push_str(SUMMARY_NEWLINE);
    write_file(&path, &text)?;
    Ok(path)
}

pub(super) fn read_json(path: &std::path::Path) -> super::Result<serde_json::Value> {
    let content = read_file(path)?;
    serde_json::from_str(&content).map_err(|source| super::Error::ParseJson {
        path: path.display().to_string(),
        source,
    })
}

pub(super) fn assert_equal(left: &std::path::Path, right: &std::path::Path) -> super::Result<()> {
    let left_content = read_file(left)?;
    let right_content = read_file(right)?;
    if left_content == right_content {
        Ok(())
    } else {
        Err(super::Error::NonDeterministicValidCsv)
    }
}

pub(super) fn read_file(path: &std::path::Path) -> super::Result<String> {
    std::fs::read_to_string(path).map_err(|source| super::Error::ReadFile {
        path: path.display().to_string(),
        source,
    })
}

pub(super) fn write_file(path: &std::path::Path, content: &str) -> super::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| super::Error::CreateDir {
            path: parent.display().to_string(),
            source,
        })?;
    }
    std::fs::write(path, content).map_err(|source| super::Error::WriteFile {
        path: path.display().to_string(),
        source,
    })
}
