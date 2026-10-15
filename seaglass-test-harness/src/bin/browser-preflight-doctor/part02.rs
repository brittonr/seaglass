struct CheckResultContext {
    label: &'static str,
    success_detail: &'static str,
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because failed checks format owned harness diagnostics"))]
fn check_result(
    result: Result<(), seaglass_test_harness::harness::HarnessError>,
    context: CheckResultContext,
) -> seaglass_test_harness::preflight::PreflightCheck {
    match result {
        Ok(()) => seaglass_test_harness::preflight::pass(context.label, context.success_detail),
        Err(error) => seaglass_test_harness::preflight::fail(context.label, error.to_string()),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "the filesystem shell converts every probe outcome into structured preflight evidence rather than panicking"))]
fn artifact_root_check(path: &str) -> seaglass_test_harness::preflight::PreflightCheck {
    if path.trim().is_empty() {
        return seaglass_test_harness::preflight::fail(ARTIFACT_ROOT_LABEL, "artifact root is empty");
    }
    if unsafe_artifact_root(path) {
        return seaglass_test_harness::preflight::fail(
            ARTIFACT_ROOT_LABEL,
            "artifact root must not be inside checked-in examples",
        );
    }
    let root = std::path::Path::new(path);
    if let Err(error) = std::fs::create_dir_all(root) {
        return seaglass_test_harness::preflight::fail(ARTIFACT_ROOT_LABEL, error.to_string());
    }
    let probe_path = root.join(PREFLIGHT_PROBE_FILE);
    match write_then_remove_probe(&probe_path) {
        Ok(()) => seaglass_test_harness::preflight::pass(ARTIFACT_ROOT_LABEL, "artifact root is writable"),
        Err(error) => seaglass_test_harness::preflight::fail(ARTIFACT_ROOT_LABEL, error.to_string()),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because path normalization allocates an owned string"))]
fn unsafe_artifact_root(path: &str) -> bool {
    let normalized = path.trim().replace('\\', "/");
    normalized == "examples"
        || normalized.starts_with("examples/")
        || normalized.contains("/examples/")
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this imperative shell performs filesystem writes and removal"))]
fn write_then_remove_probe(path: &std::path::Path) -> Result<(), std::io::Error> {
    std::fs::write(path, "preflight")?;
    std::fs::remove_file(path)?;
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because failed viewport probes allocate owned diagnostic strings"))]
fn viewport_facts(result: Result<seaglass_test_harness::harness::ViewportSnapshot, seaglass_test_harness::harness::HarnessError>) -> seaglass_test_harness::preflight::ViewportFacts {
    match result {
        Ok(viewport) => seaglass_test_harness::preflight::ViewportFacts::configured(
            viewport.width,
            viewport.height,
            viewport.device_scale_factor,
        ),
        Err(error) => seaglass_test_harness::preflight::ViewportFacts::unknown(error.to_string()),
    }
}

const fn exit_code_for_outcome(outcome: seaglass_test_harness::preflight::PreflightOutcome) -> std::process::ExitCode {
    match outcome {
        seaglass_test_harness::preflight::PreflightOutcome::Ready => std::process::ExitCode::SUCCESS,
        seaglass_test_harness::preflight::PreflightOutcome::Blocked => std::process::ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fail_test(message: impl std::fmt::Display) -> ! {
        assert!(false, "{message}");
        std::process::abort();
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because the generic test helper formats structured failures and drops Result values"))]
    fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
        match result {
            Ok(value) => value,
            Err(error) => fail_test(format!("{context}: {error}")),
        }
    }

    #[test]
    fn parse_args_defaults_to_live_mode() {
        let options = must_ok(parse_args(Vec::<String>::new()), "defaults parse");

        assert_eq!(options.mock, None);
        assert_eq!(options.artifact_root, None);
    }

    #[test]
    fn parse_args_accepts_mock_and_artifact_root() {
        let options = must_ok(
            parse_args(strings(&[
                "--mock",
                "healthy",
                "--artifact-root",
                "target/test-artifacts/browser-preflight",
            ])),
            "mock args parse",
        );

        assert_eq!(options.mock, Some(MockCase::Healthy));
        assert_eq!(
            options.artifact_root,
            Some("target/test-artifacts/browser-preflight".to_owned())
        );
    }

    #[test]
    fn parse_args_rejects_missing_value() {
        let error = parse_args(strings(&["--mock"])).expect_err("missing value fails");

        assert!(matches!(error, Error::MissingValue("--mock")));
    }

    #[test]
    fn parse_args_rejects_unknown_mock() {
        let error = parse_args(strings(&["--mock", "unknown"])).expect_err("unknown mock fails");

        assert!(matches!(error, Error::UnknownMockCase(_)));
    }

    #[test]
    fn unsafe_artifact_root_is_rejected() {
        let check = artifact_root_check("examples/true-e2e-demo/downloads");

        assert_eq!(
            check.status,
            seaglass_test_harness::preflight::PreflightCheckStatus::Fail
        );
        assert!(check.detail.contains("checked-in examples"));
    }

    #[test]
    fn mock_healthy_is_ready_and_overlay_is_blocked() {
        let healthy = mock_report(MockCase::Healthy);
        let overlay = mock_report(MockCase::Overlay);

        assert_eq!(healthy.outcome, seaglass_test_harness::preflight::PreflightOutcome::Ready);
        assert_eq!(overlay.outcome, seaglass_test_harness::preflight::PreflightOutcome::Blocked);
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(ToString::to_string).collect()
    }
}
