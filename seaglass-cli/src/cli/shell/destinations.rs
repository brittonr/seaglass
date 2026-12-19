//! Requested file admission.
//!
//! One invocation can publish several files and read others. Functional core:
//! [`conflicts`] and [`first_pair`] decide which resolved entries may not coincide.
//! Imperative shell: [`admit_requested_files`] captures the working directory,
//! resolves parent-directory aliases, and rejects an invocation whose published
//! files would share an entry with each other or replace a file it reads.
//! `seaglass-cli`, `seaglass-run`, and `generate-data` share it so every command
//! refuses aliased files before writing anything.

use crate::cli::errors::{Error, Result};
use std::path::{Component, Path, PathBuf};

/// How an invocation uses a file named on its command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Published by this invocation. No other published file or protected source
    /// may share its entry.
    Artifact,
    /// Published under an explicit overwrite policy (`--output`). It may share an
    /// entry with a protected source, because replacing that file in place needs
    /// `--overwrite`, which the output sink enforces. It may not share an entry
    /// with another published file.
    GatedOutput,
    /// Read by this invocation. No published file except a gated output may
    /// replace it.
    ProtectedSource,
    /// The pipeline definition this invocation reads. No published file may replace
    /// it, not even a gated output: `--overwrite` exists to replace input data, and
    /// writing rows over the pipeline file would destroy the definition mid-run.
    ProtectedDefinition,
}

/// One file named on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestedFile<'a> {
    /// Name used in diagnostics, such as `--save-sg` or `the --input file`.
    pub label: &'static str,
    pub role: Role,
    pub path: &'a Path,
    /// The writer opens the existing file in place (append or truncate) instead of replacing
    /// its leaf entry, so a leaf symlink must resolve to the file the write actually reaches
    /// (`--log-file`, `--validation-report`, `--validation-csv`).
    pub follows_leaf_symlink: bool,
}

impl<'a> RequestedFile<'a> {
    pub fn artifact(label: &'static str, path: &'a Path) -> Self {
        Self {
            label,
            role: Role::Artifact,
            path,
            follows_leaf_symlink: false,
        }
    }

    /// An artifact the writer opens in place, such as `--log-file` or a validation report.
    #[cfg(test)]
    pub fn in_place_artifact(label: &'static str, path: &'a Path) -> Self {
        Self {
            label,
            role: Role::Artifact,
            path,
            follows_leaf_symlink: true,
        }
    }

    pub fn gated_output(label: &'static str, path: &'a Path) -> Self {
        Self {
            label,
            role: Role::GatedOutput,
            path,
            follows_leaf_symlink: false,
        }
    }

    pub fn protected_source(label: &'static str, path: &'a Path) -> Self {
        Self {
            label,
            role: Role::ProtectedSource,
            path,
            follows_leaf_symlink: false,
        }
    }

    /// The pipeline definition this invocation reads; no published file may replace it.
    #[cfg(test)]
    pub fn protected_definition(label: &'static str, path: &'a Path) -> Self {
        Self {
            label,
            role: Role::ProtectedDefinition,
            path,
            follows_leaf_symlink: false,
        }
    }
}

/// A string-valued command-line argument that names a file.
#[derive(Debug, Clone, Copy)]
pub struct FileArgument {
    pub id: &'static str,
    pub label: &'static str,
    pub role: Role,
    pub follows_leaf_symlink: bool,
}

impl FileArgument {
    pub const fn artifact(id: &'static str, label: &'static str) -> Self {
        Self {
            id,
            label,
            role: Role::Artifact,
            follows_leaf_symlink: false,
        }
    }

    /// An artifact the command opens in place, such as `--log-file` or a validation report.
    pub const fn in_place_artifact(id: &'static str, label: &'static str) -> Self {
        Self {
            id,
            label,
            role: Role::Artifact,
            follows_leaf_symlink: true,
        }
    }

    pub const fn gated_output(id: &'static str, label: &'static str) -> Self {
        Self {
            id,
            label,
            role: Role::GatedOutput,
            follows_leaf_symlink: false,
        }
    }

    pub const fn protected_source(id: &'static str, label: &'static str) -> Self {
        Self {
            id,
            label,
            role: Role::ProtectedSource,
            follows_leaf_symlink: false,
        }
    }

    /// The pipeline definition the command reads; no published file may replace it.
    pub const fn protected_definition(id: &'static str, label: &'static str) -> Self {
        Self {
            id,
            label,
            role: Role::ProtectedDefinition,
            follows_leaf_symlink: false,
        }
    }
}

struct ResolvedFile<'a> {
    file: RequestedFile<'a>,
    entry: PathBuf,
}

/// Imperative shell: collect the files a command was asked to use.
///
/// Arguments the command does not define, or the operator did not pass, are
/// skipped.
pub fn from_arguments<'a>(
    matches: &'a clap::ArgMatches,
    arguments: &[FileArgument],
) -> Vec<RequestedFile<'a>> {
    arguments
        .iter()
        .filter_map(|argument| {
            matches
                .try_get_one::<String>(argument.id)
                .ok()
                .flatten()
                .map(|path| RequestedFile {
                    label: argument.label,
                    role: argument.role,
                    path: Path::new(path),
                    follows_leaf_symlink: argument.follows_leaf_symlink,
                })
        })
        .collect()
}

/// The one-character path that `convert` and `--report-json` treat as stdin/stdout.
const STDIO_PATH: &str = "-";

/// Refuse `-` for a flag that does not read stdin or write stdout.
///
/// Only `convert` and `seaglass-run --report-json` document `-`; for every other file flag it
/// was taken as a literal file name, so a run that looked like it wrote stdout left a file
/// called `-` behind and printed logs instead.
pub fn reject_stdio_path(label: &str, path: &Path) -> Result<()> {
    if path == Path::new(STDIO_PATH) {
        return Err(Error::InvalidArguments {
            message: format!(
                "{label} '-' is not stdin/stdout here; pass a file path (only `convert` and `seaglass-run --report-json` use '-' for stdin/stdout)"
            ),
        });
    }
    Ok(())
}

/// Imperative shell: refuse `-` for any of the named file arguments.
pub fn reject_stdio_paths(matches: &clap::ArgMatches, arguments: &[FileArgument]) -> Result<()> {
    for argument in arguments {
        if let Ok(Some(path)) = matches.try_get_one::<String>(argument.id) {
            reject_stdio_path(argument.label, Path::new(path))?;
        }
    }
    Ok(())
}

/// Reject an invocation whose published files could destroy each other or a
/// file it reads.
///
/// Identical paths collide without touching the filesystem. Otherwise parent
/// directories resolve (symlinks, `..`) against the working directory while the
/// leaf stays unresolved, because publication replaces the leaf entry instead of
/// following its symlink. Nothing is resolved when no pair of the requested files
/// can conflict. A protected source that cannot be resolved is skipped: its own
/// load failure is reported by the command. This is a point-in-time admission
/// check, not a lock.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambient_env,
        reason = "CLI output-admission shell captures the working directory to compare destination entries"
    )
)]
pub fn admit_requested_files(files: &[RequestedFile<'_>]) -> Result<()> {
    debug_assert!(files.len() <= 256);
    if let Some((first, second)) = first_pair(files, |left, right| {
        conflicts(left.role, right.role) && left.path == right.path
    }) {
        return Err(conflict_error(first, second));
    }
    if first_pair(files, |left, right| conflicts(left.role, right.role)).is_none() {
        return Ok(());
    }

    let working_directory = std::env::current_dir()?;
    let mut entries = Vec::with_capacity(files.len());
    for file in files {
        if let Some(entry) = resolve_entry(file, &working_directory)? {
            entries.push(ResolvedFile { file: *file, entry });
        }
    }
    debug_assert!(entries.len() <= files.len());
    match first_pair(&entries, |left, right| {
        conflicts(left.file.role, right.file.role) && left.entry == right.entry
    }) {
        Some((first, second)) => Err(conflict_error(&first.file, &second.file)),
        None => Ok(()),
    }
}

/// Functional core: whether two files at one entry would endanger each other.
///
/// Two files this invocation only reads never do, and a gated output may
/// replace a source because `--overwrite` is its explicit opt-in.
fn conflicts(first: Role, second: Role) -> bool {
    !matches!(
        (first, second),
        (Role::ProtectedSource, Role::ProtectedSource)
            | (Role::GatedOutput, Role::ProtectedSource)
            | (Role::ProtectedSource, Role::GatedOutput)
            | (Role::ProtectedSource, Role::ProtectedDefinition)
            | (Role::ProtectedDefinition, Role::ProtectedSource)
            | (Role::ProtectedDefinition, Role::ProtectedDefinition)
    )
}

/// Functional core: the earliest pair of items that `is_same` considers equal.
fn first_pair<T>(items: &[T], is_same: impl Fn(&T, &T) -> bool) -> Option<(&T, &T)> {
    items.iter().enumerate().find_map(|(index, left)| {
        items
            .iter()
            .skip(index.saturating_add(1))
            .find(|right| is_same(left, right))
            .map(|right| (left, right))
    })
}

fn conflict_error(first: &RequestedFile<'_>, second: &RequestedFile<'_>) -> Error {
    let message = match (first.role, second.role) {
        (Role::ProtectedSource | Role::ProtectedDefinition, _) => replace_message(second, first),
        (_, Role::ProtectedSource | Role::ProtectedDefinition) => replace_message(first, second),
        _ => format!(
            "{} and {} must refer to different output destinations",
            first.label, second.label
        ),
    };
    Error::InvalidArguments { message }
}

fn replace_message(writer: &RequestedFile<'_>, source: &RequestedFile<'_>) -> String {
    format!(
        "{} must not replace {} '{}'",
        writer.label,
        source.label,
        source.path.display()
    )
}

// Publication replaces the leaf entry rather than following its symlink.
// Resolve only parent aliases; this admission check does not lock the filesystem.
fn resolve_entry(file: &RequestedFile<'_>, working_directory: &Path) -> Result<Option<PathBuf>> {
    debug_assert!(working_directory.is_absolute());

    let is_source = file.role == Role::ProtectedSource;
    // `Path::file_name` ignores a trailing separator, so `--save-sg x/` passed the check and the
    // writers created a file named `x` (or failed with "Is a directory") instead of naming the
    // mistake.
    if !is_source && has_trailing_separator(file.path) {
        return Err(Error::InvalidArguments {
            message: format!(
                "{} must name a file, not a directory '{}'",
                file.label,
                file.path.display()
            ),
        });
    }
    let Some(file_name) = file.path.file_name() else {
        if is_source {
            return Ok(None);
        }
        return Err(Error::InvalidArguments {
            message: format!(
                "{} must name a file, not '{}'",
                file.label,
                file.path.display()
            ),
        });
    };
    let parent = file.path.parent().unwrap_or_else(|| Path::new(""));
    let mut entry = match resolve_parent(parent, working_directory) {
        Ok(entry) => entry,
        Err(_) if is_source => return Ok(None),
        Err(error) => return Err(Error::output_write(file.path, error)),
    };
    entry.push(file_name);
    if file.role == Role::Artifact && entry.is_dir() {
        // The atomic writers report a bare "destination not committed: Rename" when the
        // destination is a directory, and the log writer only after the run started.
        return Err(Error::InvalidArguments {
            message: format!(
                "{} must name a file, not a directory '{}'",
                file.label,
                file.path.display()
            ),
        });
    }
    if file.follows_leaf_symlink
        || matches!(file.role, Role::ProtectedSource | Role::ProtectedDefinition)
    {
        // An in-place writer (`--log-file`, a validation report) opens the existing file, and a
        // reader opens a source through its symlink, so both reach the target: compare the
        // target, not the link. Without this, `convert link.json real.json` with `link.json`
        // pointing at `real.json` replaced the file it had just read.
        if let Ok(target) = entry.canonicalize() {
            entry = target;
        }
    }
    Ok(Some(entry))
}

fn has_trailing_separator(path: &Path) -> bool {
    let text = path.as_os_str().to_string_lossy();
    text.ends_with('/') || text.ends_with('\\')
}

fn resolve_parent(parent: &Path, working_directory: &Path) -> std::io::Result<PathBuf> {
    debug_assert!(working_directory.is_absolute());

    let mut resolved = if parent.is_absolute() {
        PathBuf::new()
    } else {
        working_directory.to_path_buf()
    };
    for component in parent.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            component => {
                resolved.push(component.as_os_str());
                resolve_parent_entry(&mut resolved)?;
            }
        }
    }
    debug_assert_ne!(resolved.as_os_str(), "");
    Ok(resolved)
}

fn resolve_parent_entry(path: &mut PathBuf) -> std::io::Result<()> {
    let mut metadata = match path.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if metadata.file_type().is_symlink() {
        *path = path.canonicalize()?;
        metadata = path.metadata()?;
    }
    if metadata.is_dir() {
        Ok(())
    } else {
        Err(std::io::Error::from(std::io::ErrorKind::NotADirectory))
    }
}

#[cfg(test)]
mod tests;
