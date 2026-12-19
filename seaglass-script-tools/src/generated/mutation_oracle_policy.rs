//! Drift check for the generated mutation oracle policy: `nickel export` of the Nickel source
//! must equal the committed JSON byte for byte.

pub const SOURCE_PATH: &str = "docs/mutation-oracle-policy.ncl";
pub const GENERATED_PATH: &str = "docs/generated/mutation-oracle-policy.json";
const NICKEL_COMMAND: &str = "nickel";
const NIX_COMMAND: &str = "nix";
const JSON_OBJECT_START: char = '{';

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read {path}: {source}")]
    Read {
        path: String,
        source: std::io::Error,
    },
    #[error("could not run {command}: {message}")]
    Command {
        command: &'static str,
        message: String,
    },
    #[error("mutation oracle policy drift: regenerate {GENERATED_PATH} with `nickel export {SOURCE_PATH} --format json`; first difference at line {line}:\n  committed: {committed}\n  exported:  {exported}")]
    Drift {
        line: usize,
        committed: String,
        exported: String,
    },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Shell: export the policy with `nickel` on PATH, else through the flake dev shell, and
/// compare it with the committed artifact.
pub fn check(repo_root: &std::path::Path) -> Result<()> {
    let exported = export(repo_root)?;
    let generated_path = repo_root.join(GENERATED_PATH);
    let committed = std::fs::read_to_string(&generated_path).map_err(|source| Error::Read {
        path: generated_path.display().to_string(),
        source,
    })?;
    compare(&committed, exported_json(&exported))
}

fn export(repo_root: &std::path::Path) -> Result<String> {
    let source = repo_root.join(SOURCE_PATH);
    let (command, output) = if nickel_available() {
        let output = std::process::Command::new(NICKEL_COMMAND)
            .arg("export")
            .arg(&source)
            .args(["--format", "json"])
            .output();
        ("nickel export", output)
    } else {
        let output = std::process::Command::new(NIX_COMMAND)
            .arg("develop")
            .arg(repo_root)
            .args(["-c", NICKEL_COMMAND, "export"])
            .arg(&source)
            .args(["--format", "json"])
            .output();
        ("nix develop -c nickel export", output)
    };
    let output = output.map_err(|error| Error::Command {
        command,
        message: error.to_string(),
    })?;
    if !output.status.success() {
        return Err(Error::Command {
            command,
            message: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    String::from_utf8(output.stdout).map_err(|error| Error::Command {
        command,
        message: error.to_string(),
    })
}

fn nickel_available() -> bool {
    std::process::Command::new(NICKEL_COMMAND)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Export output from the first line that opens the JSON object, dropping anything a dev
/// shell prints before it.
pub fn exported_json(stdout: &str) -> &str {
    let mut offset = 0;
    for line in stdout.split_inclusive('\n') {
        if line.starts_with(JSON_OBJECT_START) {
            return &stdout[offset..];
        }
        offset += line.len();
    }
    ""
}

pub fn compare(committed: &str, exported: &str) -> Result<()> {
    if committed == exported {
        return Ok(());
    }
    let mut committed_lines = committed.split_inclusive('\n');
    let mut exported_lines = exported.split_inclusive('\n');
    let mut line = 0;
    loop {
        line += 1;
        let (left, right) = (committed_lines.next(), exported_lines.next());
        if left != right {
            return Err(Error::Drift {
                line,
                committed: describe(left),
                exported: describe(right),
            });
        }
    }
}

fn describe(line: Option<&str>) -> String {
    match line {
        Some(line) if line.ends_with('\n') => line.trim_end_matches('\n').to_string(),
        Some(line) => format!("{line} (no trailing newline)"),
        None => "<end of file>".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_dev_shell_noise_before_the_json_object() {
        assert_eq!(
            exported_json("warning: dirty tree\n{\n  \"a\": 1\n}\n"),
            "{\n  \"a\": 1\n}\n"
        );
        assert_eq!(exported_json("no json\n"), "");
    }

    #[test]
    fn accepts_identical_export() {
        compare("{\n  \"a\": 1\n}\n", "{\n  \"a\": 1\n}\n").expect("identical");
    }

    #[test]
    fn reports_first_drifted_line() {
        let error = compare("{\n  \"a\": 1\n}\n", "{\n  \"a\": 2\n}\n").expect_err("drift");

        let message = error.to_string();
        assert!(message.contains("first difference at line 2"), "{message}");
        assert!(
            message.contains("\"a\": 1") && message.contains("\"a\": 2"),
            "{message}"
        );
    }

    #[test]
    fn reports_missing_trailing_newline_as_drift() {
        let error = compare("{}\n", "{}").expect_err("drift");

        assert!(error.to_string().contains("no trailing newline"));
    }
}
