#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub asset: String,
    pub missing_from: Reference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reference {
    MainRs,
    DioxusToml,
}

impl Reference {
    pub const fn label(self) -> &'static str {
        match self {
            Self::MainRs => "main.rs",
            Self::DioxusToml => "Dioxus.toml",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("could not read directory {path}: {source}")]
    ReadDir {
        path: String,
        source: std::io::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub checked_assets: usize,
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn is_success(&self) -> bool {
        self.findings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedReport {
    pub lines: Vec<String>,
    pub is_success: bool,
}

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(repo_root.components().next().is_some());

    let assets_dir = repo_root.join("seaglass-web/assets");
    let main_rs = repo_root.join("seaglass-web/src/main.rs");
    let dioxus_toml = repo_root.join("Dioxus.toml");
    let main_content = read_to_string(&main_rs)?;
    let dioxus_content = read_to_string(&dioxus_toml)?;
    let assets = collect(&assets_dir)?;
    let relative_assets = assets
        .iter()
        .map(|asset_path| crate::paths::normalize_relative_path(&assets_dir, asset_path))
        .collect::<Vec<_>>();

    Ok(evaluate_references(
        &relative_assets,
        &main_content,
        &dioxus_content,
    ))
}

pub fn evaluate_references(assets: &[String], main_content: &str, dioxus_content: &str) -> Report {
    let mut findings = Vec::with_capacity(assets.len().saturating_mul(REFERENCES_PER_ASSET));

    for asset in assets {
        collect_missing_references(asset, main_content, dioxus_content, &mut findings);
    }

    Report {
        checked_assets: assets.len(),
        findings,
    }
}

fn collect_missing_references(
    asset: &str,
    main_content: &str,
    dioxus_content: &str,
    findings: &mut Vec<Finding>,
) {
    if !main_content.contains(asset) {
        findings.push(Finding {
            asset: asset.to_string(),
            missing_from: Reference::MainRs,
        });
    }
    if !dioxus_content.contains(asset) {
        findings.push(Finding {
            asset: asset.to_string(),
            missing_from: Reference::DioxusToml,
        });
    }
}

pub fn render(report: &Report) -> RenderedReport {
    if report.is_success() {
        return RenderedReport {
            lines: vec!["All CSS assets referenced in main.rs and Dioxus.toml ✓".to_string()],
            is_success: true,
        };
    }

    let mut lines = report
        .findings
        .iter()
        .map(|finding| {
            format!(
                "MISSING in {}: {}",
                finding.missing_from.label(),
                finding.asset
            )
        })
        .collect::<Vec<_>>();
    lines.push(String::new());
    lines.push(format!(
        "ERROR: {} CSS asset(s) not referenced.",
        report.findings.len()
    ));
    lines.push("Add missing files to:".to_string());
    lines.push("  1. seaglass-web/src/main.rs  (asset!() + document::Stylesheet)".to_string());
    lines.push("  2. Dioxus.toml               ([web.resource] style array)".to_string());

    RenderedReport {
        lines,
        is_success: false,
    }
}

fn read_to_string(path: &std::path::Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.display().to_string(),
        source,
    })
}

const WALK_CAPACITY: usize = 256;
const REFERENCES_PER_ASSET: usize = 2;

fn collect(assets_dir: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
    debug_assert!(!assets_dir.as_os_str().is_empty());
    debug_assert!(WALK_CAPACITY > 0);

    Walker::new(assets_dir).finish()
}

struct Walker {
    pending: Vec<std::path::PathBuf>,
    assets: Vec<std::path::PathBuf>,
}

impl Walker {
    fn new(assets_dir: &std::path::Path) -> Self {
        debug_assert!(!assets_dir.as_os_str().is_empty());
        debug_assert!(WALK_CAPACITY > 0);

        let mut pending = Vec::with_capacity(WALK_CAPACITY);
        pending.push(assets_dir.to_path_buf());
        Self {
            pending,
            assets: Vec::with_capacity(WALK_CAPACITY),
        }
    }

    fn finish(mut self) -> Result<Vec<std::path::PathBuf>> {
        debug_assert!(self.pending.len() <= self.pending.capacity());
        debug_assert!(self.assets.len() <= self.assets.capacity());

        while let Some(path) = self.pending.pop() {
            self.collect_dir(&path)?;
        }
        self.assets.sort();
        Ok(self.assets)
    }

    fn collect_dir(&mut self, path: &std::path::Path) -> Result<()> {
        debug_assert!(!path.as_os_str().is_empty());
        debug_assert!(self.assets.len() <= self.assets.capacity());

        let entries = std::fs::read_dir(path).map_err(|source| Error::ReadDir {
            path: path.display().to_string(),
            source,
        })?;
        for entry in entries {
            let entry = entry.map_err(|source| Error::ReadDir {
                path: path.display().to_string(),
                source,
            })?;
            self.collect_entry(entry);
        }
        Ok(())
    }

    fn collect_entry(&mut self, entry: std::fs::DirEntry) {
        debug_assert!(self.pending.len() <= self.pending.capacity());
        debug_assert!(self.assets.len() <= self.assets.capacity());

        let entry_path = entry.path();
        if entry_path.is_dir() {
            self.pending.push(entry_path);
        } else if entry_path
            .extension()
            .and_then(|extension| extension.to_str())
            == Some("css")
        {
            self.assets.push(entry_path);
        }
    }
}

#[cfg(test)]
mod tests {
    const REFERENCED_ASSET_COUNT: usize = 2;
    const SINGLE_ASSET_COUNT: usize = 1;
    const SINGLE_ASSET_MISSING_BOTH_REFERENCES: usize = super::REFERENCES_PER_ASSET;

    fn write(path: &std::path::Path, content: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("parent dir");
        }
        std::fs::write(path, content).expect("write file");
    }

    #[test]
    fn accepts_referenced_by_main_and_dioxus() {
        let temp = tempfile::tempdir().expect("tempdir");
        write(&temp.path().join("seaglass-web/assets/base.css"), "body {}");
        write(
            &temp
                .path()
                .join("seaglass-web/assets/primitives/button.css"),
            ".button {}",
        );
        write(
            &temp.path().join("seaglass-web/src/main.rs"),
            "asset!(\"/assets/base.css\"); asset!(\"/assets/primitives/button.css\");",
        );
        write(
            &temp.path().join("Dioxus.toml"),
            "style = [\"base.css\", \"primitives/button.css\"]",
        );

        let check_result = super::check(temp.path()).expect("check_result");

        assert!(check_result.is_success());
        assert_eq!(check_result.checked_assets, REFERENCED_ASSET_COUNT);
    }

    #[test]
    fn evaluates_references_without_filesystem() {
        let assets = vec!["base.css".to_string(), "primitives/button.css".to_string()];

        let check_result = super::evaluate_references(
            &assets,
            "asset!(\"/assets/base.css\"); asset!(\"/assets/primitives/button.css\");",
            "style = [\"base.css\", \"primitives/button.css\"]",
        );

        assert!(check_result.is_success());
        assert_eq!(check_result.checked_assets, REFERENCED_ASSET_COUNT);
    }

    #[test]
    fn evaluates_missing_references_without_filesystem() {
        let assets = vec!["missing.css".to_string()];

        let check_result = super::evaluate_references(&assets, "fn main() {};", "style = []");

        assert!(!check_result.is_success());
        assert_eq!(check_result.checked_assets, SINGLE_ASSET_COUNT);
        assert_eq!(
            check_result.findings.len(),
            SINGLE_ASSET_MISSING_BOTH_REFERENCES
        );
    }

    #[test]
    fn renders_success_output() {
        let check_result = super::Report {
            checked_assets: SINGLE_ASSET_COUNT,
            findings: Vec::new(),
        };

        let rendered = super::render(&check_result);

        assert!(rendered.is_success);
        assert_eq!(
            rendered.lines,
            vec!["All CSS assets referenced in main.rs and Dioxus.toml ✓".to_string()]
        );
    }

    #[test]
    fn renders_failure_output() {
        let check_result = super::Report {
            checked_assets: SINGLE_ASSET_COUNT,
            findings: vec![super::Finding {
                asset: "missing.css".to_string(),
                missing_from: super::Reference::MainRs,
            }],
        };

        let rendered = super::render(&check_result);

        assert!(!rendered.is_success);
        assert_eq!(
            rendered.lines,
            vec![
                "MISSING in main.rs: missing.css".to_string(),
                String::new(),
                "ERROR: 1 CSS asset(s) not referenced.".to_string(),
                "Add missing files to:".to_string(),
                "  1. seaglass-web/src/main.rs  (asset!() + document::Stylesheet)".to_string(),
                "  2. Dioxus.toml               ([web.resource] style array)".to_string(),
            ]
        );
    }

    #[test]
    fn reports_missing_asset_references() {
        let temp = tempfile::tempdir().expect("tempdir");
        write(
            &temp.path().join("seaglass-web/assets/missing.css"),
            ".missing {}",
        );
        write(
            &temp.path().join("seaglass-web/src/main.rs"),
            "fn main() {};",
        );
        write(&temp.path().join("Dioxus.toml"), "style = []");

        let check_result = super::check(temp.path()).expect("check_result");

        assert!(!check_result.is_success());
        assert_eq!(
            check_result.findings.len(),
            SINGLE_ASSET_MISSING_BOTH_REFERENCES
        );
        assert!(check_result.findings.iter().any(|finding| {
            finding.asset == "missing.css" && finding.missing_from == super::Reference::MainRs
        }));
        assert!(check_result.findings.iter().any(|finding| {
            finding.asset == "missing.css" && finding.missing_from == super::Reference::DioxusToml
        }));
    }
}
