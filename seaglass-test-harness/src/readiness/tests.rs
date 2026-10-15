    use super::*;

    const APP_URL: &str = "http://localhost:8090";
    const BRIDGE_URL: &str = "http://127.0.0.1:8234/v1";
    const READY_SELECTOR: &str = ".dock-tab";
    const VIEWPORT_HEIGHT: u32 = 768;
    const VIEWPORT_WIDTH: u32 = 1024;

    #[test]
    fn healthy_environment_reports_ready_without_diagnostics() {
        let report = classify_preflight(healthy_facts());

        assert_eq!(report.outcome, PreflightOutcome::Ready);
        assert!(report.diagnostics.is_empty());
        assert!(render_preflight_report(&report).contains("prerequisites"));
    }

    #[test]
    fn bridge_unreachable_fails_closed() {
        let facts = BrowserPreflightFacts::with_bridge_blocker(
            BRIDGE_URL,
            APP_URL,
            READY_SELECTOR,
            "connection refused",
        );

        let report = classify_preflight(facts);

        assert_eq!(report.outcome, PreflightOutcome::Blocked);
        assert!(has_failure(&report, PreflightFailureClass::BridgeUnreachable));
    }

    #[test]
    fn app_not_ready_fails_closed() {
        let mut facts = healthy_facts();
        facts.app_ready = fail(APP_READY_LABEL, "ready selector missing");

        let report = classify_preflight(facts);

        assert!(has_failure(&report, PreflightFailureClass::AppNotReady));
    }

    #[test]
    fn dioxus_rebuild_overlay_is_classified() {
        let check = overlay_absence_check("Your app is being rebuilt");
        let mut facts = healthy_facts();
        facts.rebuild_overlay_absent = check;

        let report = classify_preflight(facts);

        assert!(has_failure(&report, PreflightFailureClass::AppBuildOverlay));
        assert!(render_preflight_report(&report).contains("rebuild"));
    }

    #[test]
    fn storage_failure_is_classified_without_raw_storage_values() {
        let mut facts = healthy_facts();
        facts.storage_isolation = fail(STORAGE_LABEL, "token=local-storage-secret");

        let report = classify_preflight(facts);
        let rendered = render_preflight_report(&report);

        assert!(has_failure(
            &report,
            PreflightFailureClass::StorageUnavailable
        ));
        assert!(!rendered.contains("local-storage-secret"));
        assert!(rendered.contains("redacted"));
    }

    #[test]
    fn screenshot_console_and_artifact_failures_are_classified() {
        let mut facts = healthy_facts();
        facts.screenshot_capture = fail(SCREENSHOT_LABEL, "screenshot endpoint failed");
        facts.console_capture = fail(CONSOLE_LABEL, "console endpoint failed");
        facts.artifact_root = fail(ARTIFACT_ROOT_LABEL, "artifact root not writable");

        let report = classify_preflight(facts);

        assert!(has_failure(
            &report,
            PreflightFailureClass::ScreenshotUnavailable
        ));
        assert!(has_failure(
            &report,
            PreflightFailureClass::ConsoleUnavailable
        ));
        assert!(has_failure(
            &report,
            PreflightFailureClass::DownloadArtifactRootUnavailable
        ));
    }

    #[test]
    fn unsupported_unknown_state_fails_closed() {
        let mut facts = healthy_facts();
        facts.console_capture = unknown(CONSOLE_LABEL, "driver did not report console support");

        let report = classify_preflight(facts);

        assert!(has_failure(
            &report,
            PreflightFailureClass::UnsupportedState
        ));
    }

    #[test]
    fn missing_viewport_dimensions_fail_closed() {
        let mut facts = healthy_facts();
        facts.viewport = ViewportFacts::unknown("viewport probe failed");

        let report = classify_preflight(facts);

        assert!(has_failure(&report, PreflightFailureClass::ViewportInvalid));
    }

    fn healthy_facts() -> BrowserPreflightFacts {
        BrowserPreflightFacts::healthy(
            BRIDGE_URL,
            APP_URL,
            READY_SELECTOR,
            ViewportFacts::configured(VIEWPORT_WIDTH, VIEWPORT_HEIGHT, "1"),
        )
    }

    fn has_failure(report: &BrowserPreflightReport, class: PreflightFailureClass) -> bool {
        report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.class == class)
    }
