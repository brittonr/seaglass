pub(crate) fn read_file(repo_root: &std::path::Path, path: &'static str) -> super::Result<String> {
    std::fs::read_to_string(repo_root.join(path))
        .map_err(|source| super::Error::ReadFile { path, source })
}

pub(crate) fn read_json(
    repo_root: &std::path::Path,
    path: &'static str,
) -> super::Result<serde_json::Value> {
    let text = read_file(repo_root, path)?;
    serde_json::from_str(&text).map_err(|source| super::Error::ParseJson { path, source })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_file_reports_missing_path() {
        let temp = tempfile::tempdir().expect("tempdir");

        let error = read_file(temp.path(), "missing.json").expect_err("missing file");

        assert!(matches!(
            error,
            super::super::Error::ReadFile {
                path: "missing.json",
                ..
            }
        ));
    }

    #[test]
    fn read_json_reports_parse_error() {
        let temp = tempfile::tempdir().expect("tempdir");
        std::fs::write(temp.path().join("bad.json"), "not json").expect("write fixture");

        let error = read_json(temp.path(), "bad.json").expect_err("bad json");

        assert!(matches!(
            error,
            super::super::Error::ParseJson {
                path: "bad.json",
                ..
            }
        ));
    }
}
