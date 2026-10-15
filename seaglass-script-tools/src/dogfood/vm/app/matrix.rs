mod io;
mod model;
#[cfg(test)]
mod tests;
mod validation;

pub use model::{Error, Outcome, Result};

pub fn run(_repo_root: &std::path::Path, args: &[String]) -> Result<Outcome> {
    match args {
        [] => {
            let evidence_dir = std::env::var_os(model::EVIDENCE_ENV)
                .filter(|value| !value.is_empty())
                .map(std::path::PathBuf::from)
                .ok_or(Error::MissingEvidenceDir)?;
            if !evidence_dir.is_dir() {
                return Err(Error::MissingEvidenceDir);
            }
            check_evidence(&evidence_dir)
        }
        [flag] if flag == "--self-test" => run_self_test(),
        [flag] if flag == "--self-test-fail-closed" => run_fail_closed_self_test(),
        _ => Err(Error::Usage),
    }
}

pub fn success_line(outcome: &Outcome) -> Option<String> {
    match outcome {
        Outcome::Checked { target_count } => Some(format!(
            "dogfood vm/app matrix passed: {target_count} target(s)"
        )),
        Outcome::FailClosedSelfTestPassed => {
            Some("dogfood vm/app matrix fail-closed ok".to_owned())
        }
    }
}

pub fn exit_code_for_error(error: &Error) -> std::process::ExitCode {
    std::process::ExitCode::from(exit_code_byte_for_error(error))
}

fn exit_code_byte_for_error(error: &Error) -> u8 {
    match error {
        Error::Usage => model::USAGE_EXIT_CODE,
        Error::MissingEvidenceDir => model::MISSING_EVIDENCE_EXIT_CODE,
        _ => model::GENERAL_FAILURE_EXIT_CODE,
    }
}

fn check_evidence(evidence_dir: &std::path::Path) -> Result<Outcome> {
    debug_assert!(!model::SUMMARY_FILE.is_empty());
    debug_assert!(evidence_dir.components().next().is_some());

    let summary = io::read_existing_summary(&evidence_dir.join(model::SUMMARY_FILE))?;
    let target_count = validation::validate_summary_content(&summary)?;
    validation::validate_summary_artifacts(evidence_dir, &summary)?;
    Ok(Outcome::Checked { target_count })
}

fn run_self_test() -> Result<Outcome> {
    let temp_root = std::env::temp_dir();
    let temp =
        io::TempEvidence::create(&temp_root, model::SELF_TEST_TEMP_PREFIX, std::process::id())?;
    io::write_valid_evidence(temp.path())?;
    check_evidence(temp.path())
}

fn run_fail_closed_self_test() -> Result<Outcome> {
    match run_missing_evidence_probe() {
        Err(Error::MissingEvidenceDir) => Ok(Outcome::FailClosedSelfTestPassed),
        Ok(_) => Err(Error::FailClosedUnexpectedPass),
        Err(error) => {
            let actual = exit_code_byte_for_error(&error);
            Err(Error::FailClosedWrongExit { actual })
        }
    }
}

fn run_missing_evidence_probe() -> Result<Outcome> {
    let missing = std::env::temp_dir().join("seaglass-vm-app-missing-evidence-probe");
    io::remove_existing_path(&missing)?;
    if !missing.is_dir() {
        return Err(Error::MissingEvidenceDir);
    }
    check_evidence(&missing)
}
