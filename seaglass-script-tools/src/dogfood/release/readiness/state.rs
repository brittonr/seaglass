use super::*;

pub(super) struct Rail {
    pub(super) report: std::path::PathBuf,
    pub(super) log_dir: std::path::PathBuf,
    pub(super) failures: usize,
    pub(super) blocked: usize,
    pub(super) failed_gates: Vec<String>,
    pub(super) blocked_gates: Vec<String>,
    pub(super) optional_expensive_exclusions: Vec<String>,
    pub(super) readiness_profile: String,
}

impl Rail {
    pub(super) fn new(
        report: std::path::PathBuf,
        log_dir: std::path::PathBuf,
        readiness_profile: String,
    ) -> Self {
        Self {
            report,
            log_dir,
            failures: 0,
            blocked: 0,
            failed_gates: Vec::new(),
            blocked_gates: Vec::new(),
            optional_expensive_exclusions: vec![OPTIONAL_EXPENSIVE_EXCLUSION.to_string()],
            readiness_profile,
        }
    }

    pub(super) fn status(&self) -> Status {
        if self.blocked != 0 {
            Status::Blocked
        } else if self.failures != 0 {
            Status::Fail
        } else {
            Status::Pass
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct GateCommand {
    pub(super) program: String,
    pub(super) args: Vec<String>,
    pub(super) env: Vec<(String, String)>,
}

impl GateCommand {
    pub(super) fn new(program: impl Into<String>, args: &[&str]) -> Self {
        Self {
            program: program.into(),
            args: args.iter().map(|arg| (*arg).to_string()).collect(),
            env: Vec::new(),
        }
    }

    pub(super) fn env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    pub(super) fn display(&self) -> String {
        let env_prefix = self
            .env
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join(" ");
        let args = self.args.join(" ");
        let command = if args.is_empty() {
            self.program.clone()
        } else {
            format!("{} {args}", self.program)
        };
        if env_prefix.is_empty() {
            command
        } else {
            format!("env {env_prefix} {command}")
        }
    }
}
