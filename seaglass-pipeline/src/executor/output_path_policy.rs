//! Output path policy for native pipeline/export writes.
//!
//! Keeps untrusted pipeline configuration from turning output parameters into
//! ambient host filesystem authority.

use super::ExecutorError;
use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::path::{Component, Path, PathBuf};

/// Pure decision returned by relative output path validation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RelativeOutputPathDecision {
    pub path: PathBuf,
    pub file_name: OsString,
}

pub fn validate_relative_output_path(
    output_path: impl AsRef<Path>,
) -> Result<RelativeOutputPathDecision, ExecutorError> {
    let output_path = output_path.as_ref();
    validate_relative_path(output_path)?;
    let file_name = require_file_name(output_path)?.to_os_string();
    Ok(RelativeOutputPathDecision {
        path: output_path.to_path_buf(),
        file_name,
    })
}

/// Validated relative output path supplied by untrusted pipeline configuration.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RelativeOutputPath {
    path: PathBuf,
}

impl RelativeOutputPath {
    pub fn new(output_path: impl AsRef<Path>) -> Result<Self, ExecutorError> {
        let decision = validate_relative_output_path(output_path)?;
        Ok(Self {
            path: decision.path,
        })
    }

    pub fn as_path(&self) -> &Path {
        &self.path
    }

    pub fn display(&self) -> std::path::Display<'_> {
        self.path.display()
    }

    pub fn with_appended_suffix(&self, suffix: &str) -> Result<Self, ExecutorError> {
        if suffix.is_empty() || suffix.contains(std::path::MAIN_SEPARATOR) {
            return Err(ExecutorError::OutputPathRejected {
                path: self.path.clone(),
                reason: "output path suffix must be a non-empty file-name suffix".to_string(),
            });
        }
        let mut path_text = self.path.as_os_str().to_string_lossy().into_owned();
        path_text.push_str(suffix);
        Self::new(path_text)
    }
}

impl AsRef<Path> for RelativeOutputPath {
    fn as_ref(&self) -> &Path {
        self.as_path()
    }
}

impl TryFrom<&str> for RelativeOutputPath {
    type Error = ExecutorError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<String> for RelativeOutputPath {
    type Error = ExecutorError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&Path> for RelativeOutputPath {
    type Error = ExecutorError;

    fn try_from(value: &Path) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

/// Explicit shell-owned host filesystem authority.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TrustedOutputPath {
    path: PathBuf,
}

impl TrustedOutputPath {
    pub fn from_shell_path(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn as_path(&self) -> &Path {
        &self.path
    }
}

/// Fail-closed output policy for relative, contained writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputPathPolicy {
    allowed_root: PathBuf,
    allow_overwrite: bool,
}

impl OutputPathPolicy {
    pub fn contained_in(allowed_root: impl Into<PathBuf>) -> Self {
        Self {
            allowed_root: allowed_root.into(),
            allow_overwrite: false,
        }
    }

    pub fn for_current_dir() -> Result<Self, ExecutorError> {
        std::env::current_dir()
            .map(Self::contained_in)
            .map_err(ExecutorError::from)
    }

    pub fn with_overwrite(mut self, allow_overwrite: bool) -> Self {
        self.allow_overwrite = allow_overwrite;
        self
    }

    pub fn validate_output_path(
        &self,
        output_path: &RelativeOutputPath,
    ) -> Result<PathBuf, ExecutorError> {
        let output_path = output_path.as_path();
        validate_relative_path(output_path)?;

        let canonical_root = self.allowed_root.canonicalize().map_err(|source| {
            ExecutorError::OutputPathRejected {
                path: output_path.to_path_buf(),
                reason: format!("output policy root is unavailable: {source}"),
            }
        })?;
        let parent = output_path
            .parent()
            .filter(|path| !path.as_os_str().is_empty());
        let canonical_parent = match parent {
            Some(parent) => canonical_root
                .join(parent)
                .canonicalize()
                .map_err(|source| ExecutorError::OutputPathRejected {
                    path: output_path.to_path_buf(),
                    reason: format!("output parent is unavailable inside policy root: {source}"),
                })?,
            None => canonical_root.clone(),
        };

        if !canonical_parent.starts_with(&canonical_root) {
            return Err(ExecutorError::OutputPathRejected {
                path: output_path.to_path_buf(),
                reason: "output path escapes the allowed output root".to_string(),
            });
        }

        let leaf = require_file_name(output_path)?;
        let resolved = canonical_parent.join(leaf);
        // A directory destination would otherwise report "existing output requires explicit
        // overwrite policy" and the "pass --overwrite" hint, which cannot help. The check
        // stays on the default policy because cleanup and commit paths validate temp
        // artifacts with `allow_overwrite`, where a directory is an I/O failure instead.
        if !self.allow_overwrite && resolved.is_dir() {
            return Err(ExecutorError::OutputPathRejected {
                path: output_path.to_path_buf(),
                reason: "output path is a directory".to_string(),
            });
        }
        // A dangling symlink has no target, so `exists()` reports false and the create-new
        // open failed with a bare "File exists"; the entry itself is what overwrite replaces.
        let entry_exists = std::fs::symlink_metadata(&resolved).is_ok();
        if entry_exists && !self.allow_overwrite {
            return Err(ExecutorError::OutputPathRejected {
                path: output_path.to_path_buf(),
                reason: EXISTING_OUTPUT_REQUIRES_OVERWRITE_REASON.to_string(),
            });
        }
        Ok(resolved)
    }

    pub fn open_output_file(
        &self,
        output_path: &RelativeOutputPath,
    ) -> Result<File, ExecutorError> {
        let resolved = self.validate_output_path(output_path)?;
        let mut options = OpenOptions::new();
        options.write(true);
        if self.allow_overwrite {
            options.create(true).truncate(true);
        } else {
            options.create_new(true);
        }
        options.open(resolved).map_err(ExecutorError::from)
    }

    pub fn trust_shell_output_path(&self, output_path: impl Into<PathBuf>) -> TrustedOutputPath {
        TrustedOutputPath::from_shell_path(output_path)
    }
}

/// Reason the default output policy gives when a file exists and overwrite is denied.
///
/// The CLI turns this into "pass --overwrite"; a streaming sink must not reuse it, because
/// `--overwrite` is refused for streaming runs.
pub const EXISTING_OUTPUT_REQUIRES_OVERWRITE_REASON: &str =
    "existing output requires explicit overwrite policy";

/// Rewrite the default policy's overwrite refusal for a streaming sink.
///
/// A streaming run cannot replace an existing output (`--overwrite` is refused at planning), so
/// the native "pass --overwrite" hint the CLI derives from this reason would be wrong.
pub fn streaming_overwrite_rejection(error: ExecutorError) -> ExecutorError {
    match error {
        ExecutorError::OutputPathRejected { path, reason }
            if reason == EXISTING_OUTPUT_REQUIRES_OVERWRITE_REASON =>
        {
            ExecutorError::OutputPathRejected {
                path,
                reason: crate::streaming::sink_plan::STREAMING_EXISTING_OUTPUT_REASON.to_string(),
            }
        }
        other => other,
    }
}

pub fn validate_default_output_path(
    output_path: &RelativeOutputPath,
    allow_overwrite: bool,
) -> Result<PathBuf, ExecutorError> {
    OutputPathPolicy::for_current_dir()?
        .with_overwrite(allow_overwrite)
        .validate_output_path(output_path)
}

pub fn open_default_output_file(
    output_path: &RelativeOutputPath,
    allow_overwrite: bool,
) -> Result<File, ExecutorError> {
    OutputPathPolicy::for_current_dir()?
        .with_overwrite(allow_overwrite)
        .open_output_file(output_path)
}

fn require_file_name(output_path: &Path) -> Result<&OsStr, ExecutorError> {
    output_path
        .file_name()
        .ok_or_else(|| ExecutorError::OutputPathRejected {
            path: output_path.to_path_buf(),
            reason: "output path must name a file".to_string(),
        })
}

fn rejected_path(path: &Path, reason: &str) -> ExecutorError {
    ExecutorError::OutputPathRejected {
        path: path.to_path_buf(),
        reason: reason.to_string(),
    }
}

fn reject_empty_relative_path(path: &Path) -> Result<(), ExecutorError> {
    if path.as_os_str().is_empty() {
        return Err(rejected_path(path, "output path must not be empty"));
    }
    Ok(())
}

fn reject_absolute_relative_path(path: &Path) -> Result<(), ExecutorError> {
    if path.is_absolute() {
        return Err(rejected_path(
            path,
            "absolute output paths require a trusted shell policy; use a relative path under the allowed output root",
        ));
    }
    Ok(())
}

fn validate_relative_component(path: &Path, component: Component<'_>) -> Result<(), ExecutorError> {
    match component {
        Component::Normal(_) | Component::CurDir => Ok(()),
        Component::ParentDir => Err(rejected_path(path, "output path traversal is not allowed")),
        Component::RootDir | Component::Prefix(_) => Err(rejected_path(
            path,
            "rooted output paths require a trusted shell policy; use a relative path under the allowed output root",
        )),
    }
}

fn validate_relative_path(output_path: &Path) -> Result<(), ExecutorError> {
    reject_empty_relative_path(output_path)?;
    reject_absolute_relative_path(output_path)?;
    // `Path::file_name` ignores a trailing separator, so `sub/` passed the check and the
    // writer failed with a parent-directory error instead of naming the mistake.
    let text = output_path.as_os_str().to_string_lossy();
    if text.ends_with('/') || text.ends_with('\\') {
        return Err(rejected_path(
            output_path,
            &format!("output path must name a file, not a directory '{text}'"),
        ));
    }
    for component in output_path.components() {
        validate_relative_component(output_path, component)?;
    }
    Ok(())
}

#[cfg(test)]
pub fn relative_target_tmp_output_path(name: &str) -> RelativeOutputPath {
    RelativeOutputPath::new(Path::new("target").join("tmp").join(name))
        .expect("target/tmp output path should be relative and valid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "seaglass-output-policy-{name}-{}",
            std::process::id()
        ));
        cleanup_temp_root(&root);
        fs::create_dir_all(&root).expect("temp root should be created");
        root
    }

    fn cleanup_temp_root(root: &Path) {
        match fs::remove_dir_all(root) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("temp root should be removable: {error}"),
        }
    }

    #[test]
    fn streaming_rejection_rewords_only_the_overwrite_refusal() {
        let path = RelativeOutputPath::new("out.csv").expect("path should validate");
        let rewritten = streaming_overwrite_rejection(ExecutorError::OutputPathRejected {
            path: path.as_path().to_path_buf(),
            reason: EXISTING_OUTPUT_REQUIRES_OVERWRITE_REASON.to_string(),
        });
        let message = rewritten.to_string();
        assert!(
            message.contains("streaming sink cannot replace"),
            "{message}"
        );
        assert!(
            !message.contains(EXISTING_OUTPUT_REQUIRES_OVERWRITE_REASON),
            "the native wording would make the CLI suggest --overwrite, which streaming refuses: {message}"
        );

        let untouched = streaming_overwrite_rejection(ExecutorError::OutputPathRejected {
            path: path.as_path().to_path_buf(),
            reason: "output path is a directory".to_string(),
        });
        assert!(untouched.to_string().contains("output path is a directory"));
    }

    #[test]
    fn relative_output_path_contract_rejects_untrusted_host_authority() {
        assert!(RelativeOutputPath::new("out/result.csv").is_ok());
        assert!(RelativeOutputPath::new("target/tmp/result.csv").is_ok());
        assert!(RelativeOutputPath::new("").is_err());
        assert!(RelativeOutputPath::new("../escape.csv").is_err());
        assert!(RelativeOutputPath::new("/tmp/escape.csv").is_err());
        assert!(RelativeOutputPath::new(".").is_err());
    }

    #[test]
    fn a_trailing_separator_is_not_a_file_name() {
        // `Path::file_name` ignores a trailing separator, so `sub/` passed validation and the
        // export writer failed with `output parent is unavailable inside policy root`.
        for path in ["sub/", "sub\\"] {
            let error = validate_relative_output_path(path)
                .expect_err("a trailing separator is not a file name");
            let message = error.to_string();
            assert!(
                message.contains("must name a file, not a directory"),
                "{path}: {message}"
            );
        }
        assert!(RelativeOutputPath::new("out/").is_err());
    }

    #[test]
    fn pure_relative_output_path_decision_accepts_file_leaf() {
        let decision = validate_relative_output_path("out/result.csv")
            .expect("relative output path should validate");
        assert_eq!(decision.path, Path::new("out/result.csv"));
        assert_eq!(decision.file_name, OsStr::new("result.csv"));
    }

    #[test]
    fn pure_relative_output_path_decision_rejects_traversal() {
        let error = validate_relative_output_path("../escape.csv")
            .expect_err("traversal should be rejected");
        assert!(matches!(error, ExecutorError::OutputPathRejected { .. }));
    }

    #[test]
    fn trusted_output_path_is_distinct_from_untrusted_relative_contract() {
        let trusted = TrustedOutputPath::from_shell_path("/tmp/shell-owned.csv");
        assert_eq!(trusted.as_path(), Path::new("/tmp/shell-owned.csv"));
        assert!(RelativeOutputPath::new(trusted.as_path()).is_err());
    }

    #[test]
    fn shared_target_tmp_test_support_uses_relative_contract() {
        let path = relative_target_tmp_output_path("authority.csv");
        assert_eq!(path.as_path(), Path::new("target/tmp/authority.csv"));
    }

    #[test]
    fn relative_output_inside_root_is_allowed() {
        let root = temp_root("relative");
        fs::create_dir_all(root.join("out")).expect("output dir should be created");
        let policy = OutputPathPolicy::contained_in(&root);
        let relative = RelativeOutputPath::new("out/result.csv").expect("path should validate");
        let resolved = policy
            .validate_output_path(&relative)
            .expect("relative path should be allowed");
        assert!(resolved.starts_with(root.canonicalize().expect("root should canonicalize")));
        cleanup_temp_root(&root);
    }

    #[test]
    fn absolute_and_traversal_outputs_are_rejected() {
        assert!(RelativeOutputPath::new("../escape.csv").is_err());
        assert!(RelativeOutputPath::new("/tmp/escape.csv").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn symlink_parent_escape_is_rejected() {
        use std::os::unix::fs::symlink;
        let root = temp_root("symlink-root");
        let outside = temp_root("symlink-outside");
        symlink(&outside, root.join("link")).expect("symlink should be created");
        let policy = OutputPathPolicy::contained_in(&root);
        let relative = RelativeOutputPath::new("link/escape.csv").expect("path should validate");
        assert!(policy.validate_output_path(&relative).is_err());
        cleanup_temp_root(&root);
        cleanup_temp_root(&outside);
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_symlink_leaf_requires_the_overwrite_policy() {
        use std::os::unix::fs::symlink;
        let root = temp_root("dangling");
        symlink("missing-target.csv", root.join("result.csv")).expect("symlink should be created");
        let policy = OutputPathPolicy::contained_in(&root);
        let relative = RelativeOutputPath::new("result.csv").expect("path should validate");

        let error = policy
            .validate_output_path(&relative)
            .expect_err("an existing symlink entry needs the overwrite policy");
        assert!(
            error
                .to_string()
                .contains("existing output requires explicit overwrite policy"),
            "{error}"
        );
        let overwrite = policy.with_overwrite(true);
        assert!(
            overwrite.validate_output_path(&relative).is_ok(),
            "overwrite replaces the leaf entry"
        );
        cleanup_temp_root(&root);
    }

    #[test]
    fn a_directory_output_is_rejected_before_the_overwrite_hint() {
        let root = temp_root("directory");
        fs::create_dir_all(root.join("result.csv")).expect("directory output should be created");
        let policy = OutputPathPolicy::contained_in(&root);
        let relative = RelativeOutputPath::new("result.csv").expect("path should validate");

        let error = policy
            .validate_output_path(&relative)
            .expect_err("a directory is not an output file");
        assert!(
            error.to_string().contains("output path is a directory"),
            "{error}"
        );
        cleanup_temp_root(&root);
    }

    #[test]
    fn overwrite_requires_explicit_policy() {
        let root = temp_root("overwrite");
        fs::write(root.join("result.csv"), "keep").expect("seed file should be written");
        let policy = OutputPathPolicy::contained_in(&root);
        let relative = RelativeOutputPath::new("result.csv").expect("path should validate");
        assert!(policy.validate_output_path(&relative).is_err());
        let overwrite = policy.with_overwrite(true);
        assert!(overwrite.validate_output_path(&relative).is_ok());
        cleanup_temp_root(&root);
    }
}
