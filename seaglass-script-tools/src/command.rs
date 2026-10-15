// The current command shell and its tests define the bounded-execution pilot baseline.
// r[verify testing.bounded-command-execution.admission]
// r[verify testing.bounded-command-execution.admission.scenario.adopt]
// r[verify testing.bounded-command-execution.admission.scenario.reject]
// r[verify testing.bounded-command-execution.boundary]
// r[verify testing.bounded-command-execution.boundary.scenario.descendant-pipe]
// r[verify testing.bounded-command-execution.boundary.scenario.release-authority-rejected]
// r[verify testing.bounded-command-execution.boundary.scenario.timeout]
// r[verify testing.bounded-command-execution.inventory]
// r[verify testing.bounded-command-execution.inventory.scenario.complete]
// r[verify testing.bounded-command-execution.limits]
// r[verify testing.bounded-command-execution.limits.scenario.missing-limit]
// r[verify testing.bounded-command-execution.limits.scenario.output-flood]
// r[verify testing.bounded-command-execution.limits.scenario.success]
// r[verify testing.bounded-command-execution.parity]
// r[verify testing.bounded-command-execution.parity.scenario.failed-exit]
// r[verify testing.bounded-command-execution.parity.scenario.teardown-timeout]
// r[verify testing.bounded-command-execution.source]
// r[verify testing.bounded-command-execution.source.scenario.exact-source]

const DEFAULT_OUTPUT_LIMIT_BYTES: u64 = 16_384;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub status_code: Option<i32>,
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to run {program}: {source}")]
    Spawn {
        program: String,
        source: std::io::Error,
    },
    #[error(
        "command {program} failed with status {status:?}\nstdout:\n{stdout}\nstderr:\n{stderr}"
    )]
    Failed {
        program: String,
        status: Option<i32>,
        stdout: String,
        stderr: String,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone)]
pub struct Spec {
    program: String,
    args: Vec<String>,
    cwd: Option<std::path::PathBuf>,
    env: std::collections::BTreeMap<String, String>,
    output_limit_bytes: u64,
}

impl Spec {
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            cwd: None,
            env: std::collections::BTreeMap::new(),
            output_limit_bytes: DEFAULT_OUTPUT_LIMIT_BYTES,
        }
    }

    pub fn arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn current_dir(mut self, cwd: impl AsRef<std::path::Path>) -> Self {
        self.cwd = Some(cwd.as_ref().to_path_buf());
        self
    }

    pub fn env_default(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.entry(key.into()).or_insert_with(|| value.into());
        self
    }

    pub fn output_limit_bytes(mut self, limit: u64) -> Self {
        self.output_limit_bytes = limit;
        self
    }

    pub fn run(&self) -> Result<Output> {
        let mut command = std::process::Command::new(&self.program);
        command.args(&self.args);

        if let Some(cwd) = &self.cwd {
            command.current_dir(cwd);
        }

        for (key, value) in &self.env {
            if std::env::var_os(key).is_none() {
                command.env(key, value);
            }
        }

        let output = command.output().map_err(|source| Error::Spawn {
            program: self.program.clone(),
            source,
        })?;
        let stdout = crate::redaction::redact_and_bound(
            &String::from_utf8_lossy(&output.stdout),
            self.output_limit_bytes,
        );
        let stderr = crate::redaction::redact_and_bound(
            &String::from_utf8_lossy(&output.stderr),
            self.output_limit_bytes,
        );
        let status_code = output.status.code();
        let command_output = Output {
            status_code,
            success: output.status.success(),
            stdout,
            stderr,
        };

        if command_output.success {
            Ok(command_output)
        } else {
            Err(Error::Failed {
                program: self.program.clone(),
                status: command_output.status_code,
                stdout: command_output.stdout,
                stderr: command_output.stderr,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_success_output_with_redaction() {
        let output = Spec::new("sh")
            .arg("-c")
            .arg("printf 'token=abc12345678901234567890'")
            .run()
            .expect("command succeeds");

        assert!(output.success);
        assert!(output.stdout.contains("[REDACTED]"));
        assert!(!output.stdout.contains("abc12345678901234567890"));
    }

    #[test]
    fn reports_failure() {
        let error = Spec::new("sh")
            .arg("-c")
            .arg("printf fail >&2; exit 7")
            .run()
            .expect_err("command fails");

        assert!(error.to_string().contains("status Some(7)"));
        assert!(error.to_string().contains("fail"));
    }
}
