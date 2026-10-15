pub const TARGET: &str = "wasm32-unknown-unknown";

pub const SUPPORTED_PACKAGES: &[&str] = &[
    "docking-layout",
    "tiered-cache",
    "seaglass-constants",
    "seaglass-kernel",
    "seaglass-ui-model",
    "seaglass-registry-model",
    "seaglass-transform-polars",
    "seaglass-dataframe-model",
    "seaglass-types",
    "seaglass-transformations",
    "seaglass-data-io",
    "seaglass-pipeline-io",
    "seaglass-fileio",
    "seaglass-mapping-core",
    "seaglass-mapping-runtime",
    "seaglass-mapping",
    "seaglass-command-model",
    "seaglass-agent-session",
    "seaglass-display-model",
    "seaglass-validation-core",
    "seaglass-validation-document",
    "seaglass-validation-io",
    "seaglass-validation-viewmodel",
    "seaglass-web",
    "seaglass-ui",
    "seaglass-sql",
    "seaglass-pipeline",
    "seaglass-viewmodel",
    "seaglass-platform-core",
    "seaglass-platform",
    "seaglass-validation",
    "seaglass-nickel-eval",
    "seaglass-config-nickel",
    "seaglass-nickel-codegen",
    "seaglass-nickel",
    "seaglass-dataframe-display-adapter",
    "seaglass-document",
    "seaglass-runtime",
];

pub const NATIVE_ONLY_PACKAGES: &[&str] = &[
    "seaglass-cli",
    "seaglass-daemon",
    "seaglass-h3-proxy",
    "seaglass-transform-registry",
    "seaglass-test-harness",
    "h3-iroh",
];

#[cfg(test)]
const NATIVE_PACKAGE_COUNT: usize = 6;
#[cfg(test)]
const SUPPORTED_PACKAGE_COUNT: usize = 38;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub repo_root: std::path::PathBuf,
    pub target_dir: std::path::PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageResult {
    pub package: String,
    pub passed: bool,
    pub log_path: std::path::PathBuf,
    pub first_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub target: &'static str,
    pub target_dir: std::path::PathBuf,
    pub results: Vec<PackageResult>,
}

impl Report {
    pub fn failure_count(&self) -> u64 {
        len_to_count(self.results.iter().filter(|result| !result.passed).count())
    }

    pub fn is_success(&self) -> bool {
        self.failure_count() == 0
    }
}

fn len_to_count(len: usize) -> u64 {
    match u64::try_from(len) {
        Ok(value) => value,
        Err(_) => u64::MAX,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not create log {path}: {source}")]
    WriteLog {
        path: String,
        source: std::io::Error,
    },
    #[error("failed to run cargo for package {package}: {source}")]
    SpawnCargo {
        package: String,
        source: std::io::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn check(options: &Options) -> Result<Report> {
    let mut results = Vec::with_capacity(SUPPORTED_PACKAGES.len());
    for package in SUPPORTED_PACKAGES {
        results.push(check_package(options, package)?);
    }

    Ok(Report {
        target: TARGET,
        target_dir: options.target_dir.clone(),
        results,
    })
}

fn check_package(options: &Options, package: &str) -> Result<PackageResult> {
    debug_assert!(!package.is_empty());
    debug_assert!(options.repo_root.components().next().is_some());

    let rustc_wrapper = match std::env::var_os("RUSTC_WRAPPER") {
        Some(value) => value,
        None => std::ffi::OsString::new(),
    };
    let output = std::process::Command::new("cargo")
        .arg("check")
        .arg("-p")
        .arg(package)
        .arg("--target")
        .arg(TARGET)
        .current_dir(&options.repo_root)
        .env("CARGO_TARGET_DIR", &options.target_dir)
        .env("RUSTC_WRAPPER", rustc_wrapper)
        .output()
        .map_err(|source| Error::SpawnCargo {
            package: package.to_owned(),
            source,
        })?;

    let log_path = package_log_path(package);
    let log_content = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::write(&log_path, &log_content).map_err(|source| Error::WriteLog {
        path: log_path.display().to_string(),
        source,
    })?;

    Ok(PackageResult {
        package: package.to_owned(),
        passed: output.status.success(),
        log_path,
        first_error: first_error_line(&log_content),
    })
}

pub fn package_log_path(package: &str) -> std::path::PathBuf {
    std::path::Path::new("/tmp").join(format!("seaglass-supported-wasm-{package}.log"))
}

pub fn first_error_line(log_content: &str) -> Option<String> {
    log_content
        .lines()
        .find(|line| line.starts_with("error:") || line.starts_with("error["))
        .or_else(|| {
            log_content
                .lines()
                .find(|line| line.trim_start().starts_with("-->"))
        })
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    #[test]
    fn package_sets_are_stable_and_disjoint() {
        assert_eq!(super::SUPPORTED_PACKAGES.first(), Some(&"docking-layout"));
        assert_eq!(super::SUPPORTED_PACKAGES.last(), Some(&"seaglass-runtime"));
        assert_eq!(
            super::SUPPORTED_PACKAGES.len(),
            super::SUPPORTED_PACKAGE_COUNT
        );
        assert_eq!(
            super::NATIVE_ONLY_PACKAGES.len(),
            super::NATIVE_PACKAGE_COUNT
        );

        let wasm_set = super::SUPPORTED_PACKAGES
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        let native_set = super::NATIVE_ONLY_PACKAGES
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        assert!(wasm_set.is_disjoint(&native_set));
    }

    #[test]
    fn extracts_first_error_before_location_fallback() {
        let log = "warning: noisy\n   --> src/lib.rs:1:1\nerror[E0432]: unresolved import\n";

        assert_eq!(
            super::first_error_line(log).as_deref(),
            Some("error[E0432]: unresolved import")
        );
    }

    #[test]
    fn falls_back_to_first_location_when_no_error_prefix_exists() {
        let log = "warning: noisy\n   --> src/lib.rs:1:1\nmore detail\n";

        assert_eq!(
            super::first_error_line(log).as_deref(),
            Some("   --> src/lib.rs:1:1")
        );
    }

    #[test]
    fn package_log_paths_match_legacy_script_contract() {
        assert_eq!(
            super::package_log_path("seaglass-web"),
            std::path::Path::new("/tmp/seaglass-supported-wasm-seaglass-web.log")
        );
    }
}
