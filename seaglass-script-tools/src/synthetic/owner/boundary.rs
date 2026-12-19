use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const PROVIDER: &str = "seaglass-sample-data-provider";
const CONSUMERS: [&str; 2] = ["seaglass-pipeline", "seaglass-cli"];
// Only the provider's existing fixture-policy declarations are reserved. Runtime
// modules may import these APIs and implement adapters under any module name.
const POLICY_DECLARATIONS: &[&str] = &[
    "SyntheticDatasetSpec",
    "SyntheticColumnSpec",
    "SyntheticGenerationMode",
    "SyntheticGenerationRequest",
    "SyntheticGenerationResult",
    "generate_synthetic_dataset",
    "generate_synthetic_dataset_from_pipeline_adapter",
    "infer_synthetic_dataset_spec_from_facts",
    "synthetic_dataset_to_csv",
];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not run cargo metadata: {0}")]
    MetadataCommand(#[source] std::io::Error),
    #[error("cargo metadata failed: {0}")]
    MetadataFailed(String),
    #[error("could not parse cargo metadata: {0}")]
    MetadataParse(#[from] serde_json::Error),
    #[error("could not inspect synthetic-data source: {0}")]
    Source(#[from] std::io::Error),
    #[error("could not parse Rust source {path}: {source}")]
    ParseSource { path: String, source: syn::Error },
    #[error("synthetic-data owner boundary: {0}")]
    Boundary(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, Serialize)]
pub struct Report {
    owner: &'static str,
    consumers: [&'static str; 2],
    source_modules_checked: usize,
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
    dependencies: Vec<Dependency>,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
    path: Option<PathBuf>,
    kind: Option<String>,
}

#[derive(Deserialize)]
struct Target {
    kind: Vec<String>,
    src_path: PathBuf,
}

pub fn check(repo_root: &Path) -> Result<Report> {
    let root = repo_root.canonicalize()?;
    let output = std::process::Command::new("cargo")
        .args(["metadata", "--offline", "--locked", "--no-deps", "--format-version", "1"])
        .arg("--manifest-path")
        .arg(root.join("Cargo.toml"))
        .current_dir(&root)
        .output()
        .map_err(Error::MetadataCommand)?;
    if !output.status.success() {
        return Err(Error::MetadataFailed(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    let metadata: Metadata = serde_json::from_slice(&output.stdout)?;
    audit(&root, &metadata)
}

fn audit(root: &Path, metadata: &Metadata) -> Result<Report> {
    let package = |name: &str| -> Result<&Package> {
        metadata
            .packages
            .iter()
            .find(|package| {
                package.name == name
                    && package.manifest_path == root.join(name).join("Cargo.toml")
            })
            .ok_or_else(|| Error::Boundary(format!("missing workspace package {name}")))
    };
    let owner = package(PROVIDER)?;
    let owner_lib = root.join(PROVIDER).join("src/lib.rs");
    let owner_source = root.join(PROVIDER).join("src/synthetic_data.rs");
    if !owner_source.is_file() {
        return Err(Error::Boundary(format!(
            "provider fixture-policy module is missing: {}",
            owner_source.display()
        )));
    }
    if !parse_source(&owner_lib)?.iter().any(|item| {
        matches!(item, syn::Item::Mod(module)
            if module.ident == "synthetic_data"
                && matches!(module.vis, syn::Visibility::Public(_)))
    }) {
        return Err(Error::Boundary("provider must publicly export its synthetic_data module".into()));
    }
    if !owner.targets.iter().any(|target| {
        target.kind.iter().any(|kind| kind == "lib")
            && target.src_path == root.join(PROVIDER).join("src/lib.rs")
    }) {
        return Err(Error::Boundary("provider library target is missing".into()));
    }
    for dependency in &owner.dependencies {
        if CONSUMERS.contains(&dependency.name.as_str()) {
            return Err(Error::Boundary(format!(
                "provider must not depend on runtime crate {}",
                dependency.name
            )));
        }
    }

    let mut source_modules_checked = 0;
    for consumer in CONSUMERS {
        let runtime = package(consumer)?;
        let provider_dir = root.join(PROVIDER);
        if !runtime.dependencies.iter().any(|dependency| {
            dependency.name == PROVIDER
                && dependency.kind.is_none()
                && dependency.path.as_deref() == Some(provider_dir.as_path())
        }) {
            return Err(Error::Boundary(format!(
                "{consumer} must depend directly on local {PROVIDER} as a normal dependency"
            )));
        }
        source_modules_checked += audit_runtime_sources(&root.join(consumer).join("src"))?;
    }
    Ok(Report {
        owner: PROVIDER,
        consumers: CONSUMERS,
        source_modules_checked,
    })
}

fn parse_source(path: &Path) -> Result<Vec<syn::Item>> {
    let text = std::fs::read_to_string(path)?;
    syn::parse_file(&text)
        .map(|file| file.items)
        .map_err(|source| Error::ParseSource {
            path: path.display().to_string(),
            source,
        })
}

fn audit_runtime_sources(src: &Path) -> Result<usize> {
    let mut checked = 0;
    let mut pending = vec![src.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let path = entry.path();
            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
                checked += 1;
                for item in parse_source(&path)? {
                    audit_item(&path, &item)?;
                }
            }
        }
    }
    Ok(checked)
}

fn audit_item(path: &Path, item: &syn::Item) -> Result<()> {
    let declaration = match item {
        syn::Item::Struct(value) => Some(&value.ident),
        syn::Item::Enum(value) => Some(&value.ident),
        syn::Item::Fn(value) => Some(&value.sig.ident),
        syn::Item::Type(value) => Some(&value.ident),
        _ => None,
    };
    if let Some(ident) = declaration {
        reject_owned_declaration(path, ident)?;
    }
    if let syn::Item::Mod(module) = item {
        if let Some((_, items)) = &module.content {
            for item in items {
                audit_item(path, item)?;
            }
        }
    }
    if let syn::Item::Impl(implementation) = item {
        for item in &implementation.items {
            if let syn::ImplItem::Fn(method) = item {
                reject_owned_declaration(path, &method.sig.ident)?;
            }
        }
    }
    Ok(())
}

fn reject_owned_declaration(path: &Path, ident: &syn::Ident) -> Result<()> {
    if POLICY_DECLARATIONS.iter().any(|owned| ident == *owned) {
        return Err(Error::Boundary(format!(
            "provider-owned fixture policy declaration {ident} returned to runtime source {}",
            path.display()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(root: &Path, name: &str, dependencies: &[&str]) -> Package {
        Package {
            name: name.into(),
            manifest_path: root.join(name).join("Cargo.toml"),
            dependencies: dependencies
                .iter()
                .map(|name| Dependency {
                    name: (*name).into(),
                    path: Some(root.join(name)),
                    kind: None,
                })
                .collect(),
            targets: vec![Target {
                kind: vec!["lib".into()],
                src_path: root.join(name).join("src/lib.rs"),
            }],
        }
    }

    fn fixture(root: &Path) -> Metadata {
        for name in [PROVIDER, CONSUMERS[0], CONSUMERS[1]] {
            std::fs::create_dir_all(root.join(name).join("src")).unwrap();
        }
        std::fs::write(root.join(PROVIDER).join("src/synthetic_data.rs"), "").unwrap();
        std::fs::write(root.join(PROVIDER).join("src/lib.rs"), "pub mod synthetic_data;")
            .unwrap();
        Metadata {
            packages: vec![
                package(root, PROVIDER, &[]),
                package(root, CONSUMERS[0], &[PROVIDER]),
                package(root, CONSUMERS[1], &[PROVIDER]),
            ],
        }
    }

    #[test]
    fn rejects_fixture_policy_returning_to_runtime_modules() {
        let dir = tempfile::tempdir().unwrap();
        let metadata = fixture(dir.path());
        let runtime_src = dir.path().join(CONSUMERS[0]).join("src");
        std::fs::create_dir_all(runtime_src.join("nested")).unwrap();
        let policy_path = runtime_src.join("nested/renamed_policy.rs");
        std::fs::write(&policy_path, "pub struct SyntheticDatasetSpec;").unwrap();
        assert!(matches!(audit(dir.path(), &metadata), Err(Error::Boundary(_))));
        std::fs::write(&policy_path, "pub mod core { pub fn generate_synthetic_dataset() {} }")
            .unwrap();
        assert!(matches!(audit(dir.path(), &metadata), Err(Error::Boundary(_))));
    }

    #[test]
    fn runtime_adapter_is_allowed_but_provider_policy_declaration_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let metadata = fixture(dir.path());
        let adapter = dir.path().join(CONSUMERS[0]).join("src/synthetic_adapter.rs");
        std::fs::write(
            &adapter,
            "pub mod synthetic_data { pub fn adapt() { let _ = seaglass_sample_data_provider::synthetic_data::SyntheticGenerationMode::Valid; } }",
        )
        .unwrap();
        let report = audit(dir.path(), &metadata).unwrap();
        assert_eq!(report.source_modules_checked, 1);
        std::fs::write(
            adapter,
            "pub mod synthetic_data { pub fn adapt() {} pub struct SyntheticDatasetSpec; }",
        )
        .unwrap();
        assert!(matches!(audit(dir.path(), &metadata), Err(Error::Boundary(_))));
    }

    #[test]
    fn rejects_provider_library_without_fixture_policy_export() {
        let dir = tempfile::tempdir().unwrap();
        let metadata = fixture(dir.path());
        std::fs::write(dir.path().join(PROVIDER).join("src/lib.rs"), "pub mod adapters;").unwrap();
        assert!(matches!(audit(dir.path(), &metadata), Err(Error::Boundary(_))));
    }

    #[test]
    fn rejects_consumer_without_normal_provider_dependency() {
        let dir = tempfile::tempdir().unwrap();
        let mut metadata = fixture(dir.path());
        metadata.packages[2].dependencies[0].kind = Some("dev".into());
        assert!(matches!(audit(dir.path(), &metadata), Err(Error::Boundary(_))));
    }
}
