const TEXT_ARTIFACT_LIMIT_BYTES: u64 = 65_536;

#[test]
    fn storage_diff_artifact_records_malformed_current_storage_without_failing() {
        let bundle = FailureBundle {
            local_storage_json: Some("{not-json".to_owned()),
            summary_context: FailureSummaryContext {
                storage_context: Some(FailureStorageContext {
                    isolation_mode: "fresh_storage".to_owned(),
                    seeded_keys: Vec::new(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let manifest = plan_failure_bundle_artifacts(&bundle).expect("manifest should plan");
        let storage_diff = artifact_text(&manifest, STORAGE_DIFF_ARTIFACT_NAME);

        assert!(storage_diff.contains("malformed"));
        assert!(storage_diff.contains("fresh_storage"));
        assert!(
            artifact_text(&manifest, SUMMARY_ARTIFACT_NAME).contains(STORAGE_DIFF_ARTIFACT_NAME)
        );
    }

    #[test]
    fn failure_summary_artifact_reports_actionable_redacted_context() {
        const STEP_ELAPSED_MS: u64 = 150;

        let bundle = FailureBundle {
            console_logs: vec![
                crate::driver::ConsoleEntry {
                    level: crate::driver::ConsoleLevel::Error,
                    text: "console useful-stack-frame Authorization=Bearer-secret".to_owned(),
                },
                crate::driver::ConsoleEntry {
                    level: crate::driver::ConsoleLevel::Log,
                    text: "chatty log should not summarize".to_owned(),
                },
            ],
            steps: vec![StepRecord {
                label: "clicked Apply".to_owned(),
                elapsed_ms: STEP_ELAPSED_MS,
            }],
            error_message: "App not idle token=error-secret".to_owned(),
            capture_errors: vec!["screenshot: driver unavailable".to_owned()],
            summary_context: FailureSummaryContext {
                failure_phase: Some("app idle wait".to_owned()),
                app_idle_pending_labels: vec!["command_application".to_owned()],
                ..Default::default()
            },
            ..Default::default()
        };

        let manifest = plan_failure_bundle_artifacts(&bundle).expect("manifest should plan");
        let summary = artifact_text(&manifest, SUMMARY_ARTIFACT_NAME);

        assert!(summary.contains("App not idle"));
        assert!(summary.contains("app idle wait"));
        assert!(summary.contains("clicked Apply"));
        assert!(summary.contains(&format!("{STEP_ELAPSED_MS} ms")));
        assert!(summary.contains("Error: console useful-stack-frame"));
        assert!(summary.contains("command_application"));
        assert!(summary.contains("screenshot: driver unavailable"));
        assert!(summary.contains(STEPS_ARTIFACT_NAME));
        assert!(!summary.contains("Bearer-secret"));
        assert!(!summary.contains("error-secret"));
        assert!(!summary.contains("chatty log should not summarize"));
    }

    #[test]
    fn failure_summary_artifact_redacts_capture_errors_and_malformed_facts() {
        const STEP_ELAPSED_MS: u64 = 10;

        let step = StepRecord {
            label: "entered token=step-secret".to_owned(),
            elapsed_ms: STEP_ELAPSED_MS,
        };
        let pending_labels = vec!["api_key=pending-secret".to_owned()];
        let capture_errors = vec!["screenshot: password=capture-secret".to_owned()];
        let artifact = plan_failure_summary_artifact(FailureSummaryFacts {
            error_message: "failed secret=reason-secret",
            failure_phase: Some("body"),
            steps: std::slice::from_ref(&step),
            console_logs: &[],
            app_idle_pending_labels: &pending_labels,
            timing_records: &[],
            retry_context: None,
            selector_contexts: &[],
            storage_context: None,
            preflight_context: None,
            capture_errors: &capture_errors,
            artifact_file_names: vec!["../token=bad", CONSOLE_ARTIFACT_NAME],
        })
        .expect("summary should plan");
        let summary = std::str::from_utf8(&artifact.contents).expect("summary should be utf-8");

        assert!(summary.contains(SUMMARY_INVALID_ARTIFACT_REFERENCE));
        assert!(summary.contains(CONSOLE_ARTIFACT_NAME));
        assert!(summary.contains(REDACTED_ARTIFACT_TEXT));
        for secret in [
            "step-secret",
            "pending-secret",
            "capture-secret",
            "reason-secret",
            "token=bad",
        ] {
            assert!(!summary.contains(secret), "summary leaked {secret}");
        }
    }

    #[test]
    fn failure_summary_artifact_truncates_excessive_size() {
        const STEP_ELAPSED_MS: u64 = 20;
        const OVERSIZED_STEP_REPETITIONS: usize = 16_384;

        let step = StepRecord {
            label: format!(
                "token=oversized-secret {}",
                "visible-step ".repeat(OVERSIZED_STEP_REPETITIONS)
            ),
            elapsed_ms: STEP_ELAPSED_MS,
        };
        let artifact = plan_failure_summary_artifact(FailureSummaryFacts {
            error_message: "large summary",
            failure_phase: Some("body"),
            steps: std::slice::from_ref(&step),
            console_logs: &[],
            app_idle_pending_labels: &[],
            timing_records: &[],
            retry_context: None,
            selector_contexts: &[],
            storage_context: None,
            preflight_context: None,
            capture_errors: &[],
            artifact_file_names: vec![STEPS_ARTIFACT_NAME],
        })
        .expect("summary should plan");
        let summary = std::str::from_utf8(&artifact.contents).expect("summary should be utf-8");

        assert!(summary.contains("[truncated]"));
        assert!(!summary.contains("oversized-secret"));
    }

    #[test]
    fn text_artifact_facts_plan_redacts_without_driver_or_filesystem() {
        let artifact = plan_text_artifact_from_facts(TextArtifactFacts {
            file_name: PAGE_TEXT_ARTIFACT_NAME,
            text: "visible token=secret",
            max_bytes: TEXT_ARTIFACT_LIMIT_BYTES,
        })
        .expect("text artifact should plan");

        assert_eq!(artifact.file_name, PAGE_TEXT_ARTIFACT_NAME);
        assert_eq!(
            std::str::from_utf8(&artifact.contents).expect("artifact should be utf-8"),
            format!("visible {REDACTED_ARTIFACT_TEXT}")
        );
    }

    #[test]
    fn text_artifact_plan_rejects_unsafe_file_name() {
        let error = plan_text_artifact("../page-text.txt", "hello", TEXT_ARTIFACT_LIMIT_BYTES)
            .expect_err("path traversal should be rejected");

        assert_eq!(
            error,
            FailureArtifactManifestError::UnsafeFileName("../page-text.txt".to_owned())
        );
    }

    #[test]
    fn text_artifact_plan_rejects_empty_limit() {
        const EMPTY_LIMIT_BYTES: u64 = 0;

        let error = plan_text_artifact(PAGE_TEXT_ARTIFACT_NAME, "hello", EMPTY_LIMIT_BYTES)
            .expect_err("empty truncation limit should be rejected");

        assert_eq!(error, FailureArtifactManifestError::EmptyByteLimit);
    }

    fn artifact_text<'a>(manifest: &'a FailureArtifactManifest, file_name: &str) -> &'a str {
        let artifact = manifest
            .artifacts
            .iter()
            .find(|artifact| artifact.file_name == file_name)
            .expect("artifact should exist");
        std::str::from_utf8(&artifact.contents).expect("artifact should be utf-8")
    }

    #[test]
    fn failure_bundle_write_creates_directory() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = FailureBundle {
            error_message: "test error".to_owned(),
            page_text: Some("hello".to_owned()),
            steps: vec![StepRecord {
                label: "step1".to_owned(),
                elapsed_ms: 100,
            }],
            ..Default::default()
        };
        let result = bundle.write_to_disk(dir.path(), "my_test");
        assert!(result.is_ok());
        let bundle_dir = result.unwrap();
        assert!(bundle_dir.join("page-text.txt").exists());
        assert!(bundle_dir.join("steps.json").exists());
        assert!(bundle_dir.join(SUMMARY_ARTIFACT_NAME).exists());
        // Screenshot not written when None
        assert!(!bundle_dir.join("screenshot.png").exists());
    }

    #[test]
    fn failure_bundle_write_uses_unique_directories() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = FailureBundle {
            error_message: "test error".to_owned(),
            ..Default::default()
        };

        let first = bundle.write_to_disk(dir.path(), "my_test").unwrap();
        let second = bundle.write_to_disk(dir.path(), "my_test").unwrap();

        assert_ne!(first, second);
        assert!(first.exists());
        assert!(second.exists());
    }
