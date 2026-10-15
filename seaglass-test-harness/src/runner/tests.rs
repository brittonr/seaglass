    use super::*;



    const LOCALHOST_APP_URL: &str = "http://localhost:8090";
    const SEEDED_APP_URL: &str = "http://127.0.0.1:8090";
    const NON_LOCALHOST_APP_URL: &str = "http://example.invalid:8090";

    #[test]
    fn seeded_storage_app_url_uses_loopback_alias_for_localhost() {
        assert_eq!(seeded_storage_app_url(LOCALHOST_APP_URL), SEEDED_APP_URL);
    }

    #[test]
    fn seeded_storage_app_url_preserves_non_localhost_origins() {
        assert_eq!(
            seeded_storage_app_url(NON_LOCALHOST_APP_URL),
            NON_LOCALHOST_APP_URL
        );
    }

    #[test]
    fn selector_contexts_capture_safe_helper_labels() {
        let contexts = selector_contexts_for_error(&crate::harness::HarnessError::ElementNotFound {
            selector: "[data-testid='apply-button']".to_owned(),
            text: "Apply".to_owned(),
        });

        assert_eq!(contexts.len(), 1);
        assert_eq!(contexts[0].source, "element_lookup");
        assert_eq!(contexts[0].label, "[data-testid='apply-button']");
        assert_eq!(contexts[0].expected, "text=Apply");
    }

    #[test]
    fn storage_contexts_capture_storage_sensitive_modes() {
        let seeded = storage_context_for_isolation(&TestIsolationMode::SeededStorage {
            entries: vec![("seed-key".to_owned(), "seed-value".to_owned())],
        })
        .expect("seeded storage should produce context");
        let fresh = storage_context_for_isolation(&TestIsolationMode::FreshStorage)
            .expect("fresh storage should produce context");

        assert_eq!(seeded.isolation_mode, "seeded_storage");
        assert_eq!(seeded.seeded_keys, vec!["seed-key".to_owned()]);
        assert_eq!(fresh.isolation_mode, "fresh_storage");
        assert!(storage_context_for_isolation(&TestIsolationMode::FreshTab).is_none());
    }

    #[tokio::test]
    async fn normalize_data_table_view_executes_one_activation_script() {
        let driver =
            crate::drivers::mock::MockDriver::new().with_js_result(crate::dom_queries::DATA_TABLE_VIEW_ACTIVATION_CLICKED);
        let harness = crate::harness::WebTestHarness::new(
            driver.clone(),
            crate::config::load_test_config(None).expect("default config should load"),
        )
        .await
        .expect("mock harness should initialize");

        normalize_data_table_view(&harness)
            .await
            .expect("data table normalization should pass");
        let scripts = driver.executed_scripts();
        assert_eq!(scripts.len(), 1);
        assert!(
            scripts
                .iter()
                .any(|script| script.contains(crate::dom_queries::DATA_TABLE_TAB_TEST_ID)),
            "activation script should target data table tab: {scripts:?}"
        );
    }

    #[tokio::test]
    async fn normalize_data_table_view_tolerates_missing_tab() {
        let driver =
            crate::drivers::mock::MockDriver::new().with_js_result(crate::dom_queries::DATA_TABLE_VIEW_ACTIVATION_MISSING);
        let harness = crate::harness::WebTestHarness::new(
            driver.clone(),
            crate::config::load_test_config(None).expect("default config should load"),
        )
        .await
        .expect("mock harness should initialize");

        normalize_data_table_view(&harness)
            .await
            .expect("missing data table tab should not fail setup");
        assert_eq!(driver.executed_scripts().len(), 1);
    }

    #[test]
    fn retry_attempt_timing_records_attempt_metadata_without_browser_io() {
        const ATTEMPT: u32 = 2;
        const ATTEMPT_ELAPSED_MS: u128 = 250;
        const MAX_ATTEMPTS: u32 = 3;

        let record = retry_attempt_timing_record(
            "interaction_retry_test",
            ATTEMPT,
            MAX_ATTEMPTS,
            crate::timing::TimingOutcome::Timeout,
            ATTEMPT_ELAPSED_MS,
        );

        assert_eq!(record.test_name, "interaction_retry_test");
        assert_eq!(record.span_kind, crate::timing::TimingSpanKind::Lifecycle);
        assert_eq!(record.operation, RETRY_ATTEMPT_TIMING_OPERATION);
        assert_eq!(record.target, Some("attempt=2/3".to_owned()));
        assert_eq!(record.outcome, crate::timing::TimingOutcome::Timeout);
        assert_eq!(record.elapsed_ms, ATTEMPT_ELAPSED_MS);
    }

    #[test]
    fn retry_contexts_capture_attempt_metadata_without_browser_io() {
        const ATTEMPT: u32 = 2;
        const MAX_ATTEMPTS: u32 = 3;

        let context = retry_context_for_error(
            &crate::harness::HarnessError::Timeout(std::time::Duration::from_secs(1)),
            AttemptMetadata {
                attempt: ATTEMPT,
                max_attempts: MAX_ATTEMPTS,
                started: seaglass_test_time::merge_instant(),
            },
        );

        assert_eq!(context.attempt, ATTEMPT);
        assert_eq!(context.max_attempts, MAX_ATTEMPTS);
        assert_eq!(context.failure_class, "Timeout");
    }
