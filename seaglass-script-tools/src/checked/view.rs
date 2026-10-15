const WRITE_ARG: &str = "--write";
const NICKEL_COMMAND: &str = "nickel";
const NIX_COMMAND: &str = "nix";
const NIXPKGS_NICKEL: &str = "nixpkgs#nickel";
const NICKEL_EXPORT_COMMAND: &str = "nickel export";
const NIX_NICKEL_EXPORT_COMMAND: &str = "nix nickel export";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read {path}: {message}")]
    Read { path: String, message: String },
    #[error("failed to write {path}: {message}")]
    Write { path: String, message: String },
    #[error("failed to run {command}: {message}")]
    Command {
        command: &'static str,
        message: String,
    },
    #[error("failed to parse exported Nickel JSON from {path}: {message}")]
    ParseExport { path: String, message: String },
    #[error("checked view drift: {path}")]
    Drift { path: &'static str },
    #[error("unknown argument {arg}")]
    UnknownArgument { arg: String },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub path: &'static str,
    pub content: String,
}

impl Document {
    pub fn new(path: &'static str, content: String) -> Self {
        Self { path, content }
    }
}

pub fn parse_write_mode(args: impl IntoIterator<Item = String>) -> Result<bool> {
    let mut should_write = false;
    for arg in args {
        if arg == WRITE_ARG {
            should_write = true;
        } else {
            return Err(Error::UnknownArgument { arg });
        }
    }
    Ok(should_write)
}

pub fn export_nickel_json<T>(repo_root: &std::path::Path, relative_path: &'static str) -> Result<T>
where
    T: serde::de::DeserializeOwned,
{
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!relative_path.is_empty());

    let source_path = repo_root.join(relative_path);
    let output = if command_available(NICKEL_COMMAND) {
        std::process::Command::new(NICKEL_COMMAND)
            .arg("export")
            .arg("--format")
            .arg("json")
            .arg(&source_path)
            .output()
            .map_err(|error| Error::Command {
                command: NICKEL_EXPORT_COMMAND,
                message: error.to_string(),
            })?
    } else {
        std::process::Command::new(NIX_COMMAND)
            .arg("run")
            .arg(NIXPKGS_NICKEL)
            .arg("--")
            .arg("export")
            .arg("--format")
            .arg("json")
            .arg(&source_path)
            .output()
            .map_err(|error| Error::Command {
                command: NIX_NICKEL_EXPORT_COMMAND,
                message: error.to_string(),
            })?
    };
    if !output.status.success() {
        return Err(Error::Command {
            command: NICKEL_EXPORT_COMMAND,
            message: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    serde_json::from_slice(&output.stdout).map_err(|error| Error::ParseExport {
        path: relative_path.to_string(),
        message: error.to_string(),
    })
}

pub fn check_rendered_views(repo_root: &std::path::Path, views: &[Document]) -> Result<()> {
    for view in views {
        let current = read_to_string(repo_root, view.path)?;
        if current != view.content {
            return Err(Error::Drift { path: view.path });
        }
    }
    Ok(())
}

pub fn write_rendered_views(repo_root: &std::path::Path, views: &[Document]) -> Result<()> {
    for view in views {
        write_file(WriteRequest {
            repo_root,
            relative_path: view.path,
            content: &view.content,
        })?;
    }
    Ok(())
}

pub fn read_to_string(repo_root: &std::path::Path, relative_path: &'static str) -> Result<String> {
    let path = repo_root.join(relative_path);
    std::fs::read_to_string(&path).map_err(|error| Error::Read {
        path: path.display().to_string(),
        message: error.to_string(),
    })
}

#[derive(Debug, Clone, Copy)]
struct WriteRequest<'a> {
    repo_root: &'a std::path::Path,
    relative_path: &'static str,
    content: &'a str,
}

fn write_file(request: WriteRequest<'_>) -> Result<()> {
    let path = request.repo_root.join(request.relative_path);
    std::fs::write(&path, request.content).map_err(|error| Error::Write {
        path: path.display().to_string(),
        message: error.to_string(),
    })
}

fn command_available(command: &str) -> bool {
    std::process::Command::new(command)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_write_mode_accepts_empty_check_mode() {
        let should_write = super::parse_write_mode(Vec::<String>::new()).expect("check mode");

        assert!(!should_write);
    }

    #[test]
    fn parse_write_mode_accepts_explicit_write_mode() {
        let should_write =
            super::parse_write_mode([super::WRITE_ARG.to_string()]).expect("write mode");

        assert!(should_write);
    }

    #[test]
    fn parse_write_mode_rejects_unknown_argument() {
        let error =
            super::parse_write_mode(["--mutate".to_string()]).expect_err("unknown argument");

        assert!(error.to_string().contains("--mutate"));
    }

    #[test]
    fn constructor_records_path_and_content() {
        let view = super::Document::new("docs/view.md", "content".to_string());

        assert_eq!(view.path, "docs/view.md");
        assert_eq!(view.content, "content");
    }
}
