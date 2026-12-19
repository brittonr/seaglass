#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use seaglass_script_tools::example::true_e2e_demo::exports::{
    validate_demo_exports, DemoExportArtifact, DemoExportError, DemoExportValidationInput,
    DEFAULT_BROWSER_EXPORT_ROOT,
};

const ARG_STEP: usize = 1;
const FAILURE_EXIT_CODE: u8 = 1;
const ROOT_ENV: &str = "ROOT";
const USAGE: &str = "usage: check-true-e2e-demo-browser-exports [--artifact-root PATH] --export PATH [--export PATH ...]";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Options {
    artifact_root: String,
    exports: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            artifact_root: DEFAULT_BROWSER_EXPORT_ROOT.to_owned(),
            exports: Vec::new(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("unknown argument: {0}\n{USAGE}")]
    UnknownArgument(String),
    #[error("missing value for {0}\n{USAGE}")]
    MissingValue(&'static str),
    #[error("failed to resolve repository root: {0}")]
    ResolveRepoRoot(String),
    #[error("export artifact path is unsafe for reading: {0}")]
    UnsafeReadPath(String),
    #[error("failed to read export {path}: {source}")]
    ReadExport {
        path: String,
        source: std::io::Error,
    },
    #[error(transparent)]
    Validation(#[from] DemoExportError),
    #[error("failed to serialize report: {0}")]
    Serialize(serde_json::Error),
}

fn main() -> std::process::ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(output) => {
            println!("{output}");
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("check-true-e2e-demo-browser-exports failed: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}

fn run(args: impl IntoIterator<Item = String>) -> Result<String, Error> {
    let options = parse_args(args)?;
    let repo_root = resolve_repo_root()?;
    let contents = options
        .exports
        .iter()
        .map(|path| read_export(&repo_root, path))
        .collect::<Result<Vec<_>, _>>()?;
    let artifacts = options
        .exports
        .iter()
        .zip(contents.iter())
        .map(|(path, content)| DemoExportArtifact {
            path: path.as_str(),
            content: content.as_str(),
        })
        .collect::<Vec<_>>();
    let report = validate_demo_exports(DemoExportValidationInput {
        artifact_root: &options.artifact_root,
        artifacts,
    })?;
    serde_json::to_string_pretty(&report).map_err(Error::Serialize)
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Options, Error> {
    let args = args.into_iter().collect::<Vec<_>>();
    let mut options = Options::default();
    let mut index = 0_usize;
    while index < args.len() {
        match args[index].as_str() {
            "--artifact-root" => {
                options.artifact_root = next_value(&args, &mut index, "--artifact-root")?;
            }
            "--export" => options
                .exports
                .push(next_value(&args, &mut index, "--export")?),
            "--help" | "-h" => return Err(Error::Usage),
            other => return Err(Error::UnknownArgument(other.to_owned())),
        }
        index = index.saturating_add(ARG_STEP);
    }
    Ok(options)
}

fn next_value(args: &[String], index: &mut usize, flag: &'static str) -> Result<String, Error> {
    *index = index.saturating_add(ARG_STEP);
    args.get(*index)
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .ok_or(Error::MissingValue(flag))
}

fn resolve_repo_root() -> Result<std::path::PathBuf, Error> {
    if let Ok(root) = std::env::var(ROOT_ENV) {
        return Ok(std::path::PathBuf::from(root));
    }
    seaglass_script_tools::paths::current_repo_root()
        .map_err(|error| Error::ResolveRepoRoot(error.to_string()))
}

fn read_export(repo_root: &std::path::Path, path: &str) -> Result<String, Error> {
    if has_parent_dir_component(path) {
        return Err(Error::UnsafeReadPath(path.to_owned()));
    }
    std::fs::read_to_string(repo_root.join(path)).map_err(|source| Error::ReadExport {
        path: path.to_owned(),
        source,
    })
}

fn has_parent_dir_component(path: &str) -> bool {
    std::path::Path::new(path)
        .components()
        .any(|component| matches!(component, std::path::Component::ParentDir))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_EXPORT_COUNT: usize = 2;

    #[test]
    fn parse_args_defaults_artifact_root() {
        let options = parse_args(strings(&["--export", "target/demo.ncl"])).expect("args parse");

        assert_eq!(options.artifact_root, DEFAULT_BROWSER_EXPORT_ROOT);
        assert_eq!(options.exports, vec!["target/demo.ncl".to_owned()]);
    }

    #[test]
    fn parse_args_accepts_root_and_repeated_exports() {
        let options = parse_args(strings(&[
            "--artifact-root",
            "target/browser-exports",
            "--export",
            "target/browser-exports/demo.ncl",
            "--export",
            "target/browser-exports/demo.json",
        ]))
        .expect("args parse");

        assert_eq!(options.artifact_root, "target/browser-exports");
        assert_eq!(options.exports.len(), EXPECTED_EXPORT_COUNT);
    }

    #[test]
    fn parse_args_rejects_missing_value() {
        let error = parse_args(strings(&["--export"])).expect_err("missing value fails");

        assert!(matches!(error, Error::MissingValue("--export")));
    }

    #[test]
    fn parse_args_rejects_unknown_argument() {
        let error = parse_args(strings(&["--wat"])).expect_err("unknown arg fails");

        assert!(matches!(error, Error::UnknownArgument(_)));
    }

    #[test]
    fn read_export_rejects_parent_directory_before_io() {
        let error = read_export(std::path::Path::new("."), "../demo.ncl")
            .expect_err("parent directory path fails before read");

        assert!(matches!(error, Error::UnsafeReadPath(_)));
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(ToString::to_string).collect()
    }
}
