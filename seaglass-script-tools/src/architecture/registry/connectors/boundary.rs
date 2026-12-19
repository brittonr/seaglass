//! Guard connector neutrality and narrow connector ownership.

const CORE_DIR: &str = "seaglass-transform-registry";
const CORE_MANIFEST: &str = "seaglass-transform-registry/Cargo.toml";
#[cfg(test)]
const CORE_SOURCE_DIR: &str = "seaglass-transform-registry/src";
const PIPELINE_MANIFEST: &str = "seaglass-pipeline/Cargo.toml";
const PROVIDER_COMPOSITION: &str = "seaglass-pipeline/tests/provider_boundary.rs";
const EXTISM_COMPOSITION: &str = "seaglass-pipeline/tests/schema_ops.rs";
const FIRST_LINE: usize = 1;

const FORBIDDEN_CORE_TOKENS: &[&str] = &[
    "adapter-defaults",
    "duckdb-adapter",
    "http-webhook-adapter",
    "local-file-adapter",
    "object-store-s3-adapter",
    "postgres-rust-adapter",
    "extism-wasm-adapter",
    "duckdb",
    "futures",
    "native-tls",
    "object_store",
    "postgres",
    "postgres-native-tls",
    "rusqlite",
    "tokio",
    "local_duckdb_adapter",
    "s3_object_store_adapter",
    "postgres_adapter",
    "http_webhook_adapter",
    "extism_wasm_adapter",
    "mysql",
    "mysql_common",
    "mysql_adapter",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Owner {
    pub(crate) directory: &'static str,
    package: &'static str,
    import: &'static str,
    composition: &'static str,
}

pub(crate) const OWNERS: &[Owner] = &[
    Owner {
        directory: "seaglass-connector-local-file",
        package: "seaglass-connector-local-file",
        import: "seaglass_connector_local_file",
        composition: PROVIDER_COMPOSITION,
    },
    Owner {
        directory: "seaglass-connector-duckdb",
        package: "seaglass-connector-duckdb",
        import: "seaglass_connector_duckdb",
        composition: PROVIDER_COMPOSITION,
    },
    Owner {
        directory: "seaglass-connector-mysql",
        package: "seaglass-connector-mysql",
        import: "seaglass_connector_mysql",
        composition: PROVIDER_COMPOSITION,
    },
    Owner {
        directory: "seaglass-connector-sqlite",
        package: "seaglass-connector-sqlite",
        import: "seaglass_connector_sqlite",
        composition: PROVIDER_COMPOSITION,
    },
    Owner {
        directory: "seaglass-connector-s3",
        package: "seaglass-connector-s3",
        import: "seaglass_connector_s3",
        composition: PROVIDER_COMPOSITION,
    },
    Owner {
        directory: "seaglass-connector-postgres",
        package: "seaglass-connector-postgres",
        import: "seaglass_connector_postgres",
        composition: PROVIDER_COMPOSITION,
    },
    Owner {
        directory: "seaglass-connector-http-webhook",
        package: "seaglass-connector-http-webhook",
        import: "seaglass_connector_http_webhook",
        composition: PROVIDER_COMPOSITION,
    },
    Owner {
        directory: "seaglass-provider-extism",
        package: "seaglass-provider-extism",
        import: "seaglass_provider_extism",
        composition: EXTISM_COMPOSITION,
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub path: String,
    pub line: usize,
    pub token: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn is_success(&self) -> bool {
        self.findings.is_empty()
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
    #[error("could not read directory entry under {path}: {source}")]
    ReadDirEntry {
        path: String,
        source: std::io::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
struct Snapshot {
    core_manifest: String,
    core_sources: Vec<(String, String)>,
    owner_manifests: Vec<(String, String)>,
    composition_sources: Vec<(String, String)>,
    pipeline_manifest: String,
}

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    let snapshot = load_snapshot(repo_root)?;
    Ok(check_snapshot(&snapshot))
}

fn load_snapshot(repo_root: &std::path::Path) -> Result<Snapshot> {
    let core_root = repo_root.join(CORE_DIR);
    let core_sources = rust_sources(&core_root.join("src"))?
        .into_iter()
        .map(|path| {
            let relative = crate::paths::normalize_relative_path(repo_root, &path);
            read_file(&path).map(|content| (relative, content))
        })
        .collect::<Result<Vec<_>>>()?;
    let owner_manifests = OWNERS
        .iter()
        .map(|owner| {
            let relative = format!("{}/Cargo.toml", owner.directory);
            read_file(&repo_root.join(&relative)).map(|content| (relative, content))
        })
        .collect::<Result<Vec<_>>>()?;
    let composition_sources = [PROVIDER_COMPOSITION, EXTISM_COMPOSITION]
        .into_iter()
        .map(|relative| {
            read_file(&repo_root.join(relative)).map(|content| (relative.to_string(), content))
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(Snapshot {
        core_manifest: read_file(&repo_root.join(CORE_MANIFEST))?,
        core_sources,
        owner_manifests,
        composition_sources,
        pipeline_manifest: read_file(&repo_root.join(PIPELINE_MANIFEST))?,
    })
}

fn check_snapshot(snapshot: &Snapshot) -> Report {
    let mut findings = Vec::new();
    for token in FORBIDDEN_CORE_TOKENS {
        collect_token_findings(CORE_MANIFEST, &snapshot.core_manifest, token, &mut findings);
        for (path, source) in &snapshot.core_sources {
            collect_token_findings(path, source, token, &mut findings);
        }
    }

    for owner in OWNERS {
        let manifest_path = format!("{}/Cargo.toml", owner.directory);
        let manifest = snapshot
            .owner_manifests
            .iter()
            .find(|(path, _)| path == &manifest_path)
            .map(|(_, content)| content.as_str());
        match manifest {
            Some(content) => {
                let package_marker = format!("name = \"{}\"", owner.package);
                require_token(
                    &manifest_path,
                    content,
                    &package_marker,
                    "owner package name is missing",
                    &mut findings,
                );
                require_token(
                    &manifest_path,
                    content,
                    "seaglass-transform-registry",
                    "owner does not depend on the registry contract",
                    &mut findings,
                );
            }
            None => findings.push(Finding {
                path: manifest_path,
                line: FIRST_LINE,
                token: owner.package.to_string(),
                reason: "connector owner manifest is missing".to_string(),
            }),
        }

        require_token(
            PIPELINE_MANIFEST,
            &snapshot.pipeline_manifest,
            owner.package,
            "composition manifest does not select connector owner",
            &mut findings,
        );
        let composition = snapshot
            .composition_sources
            .iter()
            .find(|(path, _)| path == owner.composition)
            .map_or("", |(_, content)| content.as_str());
        require_token(
            owner.composition,
            composition,
            owner.import,
            "composition source does not construct connector owner explicitly",
            &mut findings,
        );
    }

    findings.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.line.cmp(&right.line))
            .then(left.token.cmp(&right.token))
    });
    Report { findings }
}

fn collect_token_findings(path: &str, content: &str, token: &str, findings: &mut Vec<Finding>) {
    for (index, line) in content.lines().enumerate() {
        if line.contains(token) {
            findings.push(Finding {
                path: path.to_string(),
                line: index.saturating_add(FIRST_LINE),
                token: token.to_string(),
                reason: "connector vendor, feature, or implementation returned to registry core"
                    .to_string(),
            });
        }
    }
}

fn require_token(
    path: &str,
    content: &str,
    token: &str,
    reason: &str,
    findings: &mut Vec<Finding>,
) {
    if !content.contains(token) {
        findings.push(Finding {
            path: path.to_string(),
            line: FIRST_LINE,
            token: token.to_string(),
            reason: reason.to_string(),
        });
    }
}

fn read_file(path: &std::path::Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.display().to_string(),
        source,
    })
}

fn rust_sources(root: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
    let mut pending = vec![root.to_path_buf()];
    let mut sources = Vec::new();
    while let Some(directory) = pending.pop() {
        let entries = std::fs::read_dir(&directory).map_err(|source| Error::ReadDir {
            path: directory.display().to_string(),
            source,
        })?;
        for entry in entries {
            let entry = entry.map_err(|source| Error::ReadDirEntry {
                path: directory.display().to_string(),
                source,
            })?;
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                sources.push(path);
            }
        }
    }
    sources.sort();
    Ok(sources)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owner_manifests() -> Vec<(String, String)> {
        OWNERS
            .iter()
            .map(|owner| {
                (
                    format!("{}/Cargo.toml", owner.directory),
                    format!(
                        "[package]\nname = \"{}\"\n[dependencies]\nseaglass-transform-registry = {{ path = \"../seaglass-transform-registry\" }}\n",
                        owner.package
                    ),
                )
            })
            .collect()
    }

    fn valid_snapshot() -> Snapshot {
        let provider_imports = OWNERS
            .iter()
            .filter(|owner| owner.composition == PROVIDER_COMPOSITION)
            .map(|owner| owner.import)
            .collect::<Vec<_>>()
            .join("\n");
        Snapshot {
            core_manifest:
                "[package]\nname = \"seaglass-transform-registry\"\n[dependencies]\nserde = \"1\"\n"
                    .to_string(),
            core_sources: vec![(
                CORE_SOURCE_DIR.to_string(),
                "pub struct Registry;".to_string(),
            )],
            owner_manifests: owner_manifests(),
            composition_sources: vec![
                (PROVIDER_COMPOSITION.to_string(), provider_imports),
                (
                    EXTISM_COMPOSITION.to_string(),
                    "seaglass_provider_extism".to_string(),
                ),
            ],
            pipeline_manifest: OWNERS
                .iter()
                .map(|owner| owner.package)
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }

    #[test]
    fn accepts_connector_neutral_core_with_explicit_owners() {
        assert!(check_snapshot(&valid_snapshot()).is_success());
    }

    #[test]
    fn rejects_vendor_dependency_in_registry_core() {
        let mut snapshot = valid_snapshot();
        snapshot.core_manifest.push_str("duckdb = \"1\"\n");

        let report = check_snapshot(&snapshot);

        assert!(report.findings.iter().any(|finding| {
            finding.path == CORE_MANIFEST
                && finding.token == "duckdb"
                && finding.reason.contains("returned")
        }));
    }

    #[test]
    fn rejects_missing_connector_owner() {
        let mut snapshot = valid_snapshot();
        snapshot
            .owner_manifests
            .retain(|(path, _)| !path.starts_with("seaglass-connector-s3/"));

        let report = check_snapshot(&snapshot);

        assert!(report.findings.iter().any(|finding| {
            finding.token == "seaglass-connector-s3"
                && finding.reason == "connector owner manifest is missing"
        }));
    }

    #[test]
    fn rejects_hidden_composition() {
        let mut snapshot = valid_snapshot();
        snapshot.composition_sources[0].1.clear();

        let report = check_snapshot(&snapshot);

        assert!(report.findings.iter().any(|finding| {
            finding.path == PROVIDER_COMPOSITION && finding.reason.contains("explicitly")
        }));
    }
}
