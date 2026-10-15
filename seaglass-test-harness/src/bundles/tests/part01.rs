use super::*;

    #[test]
    fn truncate_string_short() {
        assert_eq!(truncate_string("hello", 100), "hello");
    }

    #[test]
    fn truncate_string_at_limit() {
        let s = "abcde";
        let result = truncate_string(s, 3);
        assert!(result.starts_with("abc"));
        assert!(result.contains("[truncated]"));
    }

    #[test]
    fn truncate_string_multibyte() {
        let s = "héllo"; // é is 2 bytes
        let result = truncate_string(s, 2);
        // Should truncate at char boundary — "h" (1 byte) since byte 2 is mid-char
        assert!(result.starts_with('h'));
        assert!(result.contains("[truncated]"));
    }

    #[test]
    fn step_record_serializes() {
        let step = StepRecord {
            label: "click button".to_owned(),
            elapsed_ms: 1500,
        };
        let json = serde_json::to_string(&step).unwrap();
        assert!(json.contains("click button"));
        assert!(json.contains("1500"));
    }

    #[test]
    fn local_storage_snapshot_script_sorts_keys_before_serializing() {
        let script = local_storage_snapshot_script();

        assert!(script.contains("Object.keys(localStorage)"));
        assert!(script.contains(".sort()"));
        assert!(script.contains("Object.fromEntries"));
        assert!(script.contains("JSON.stringify"));
        assert!(script.find(".sort()").unwrap() < script.find(".map(key").unwrap());
    }

    #[test]
    fn local_storage_snapshot_json_uses_canonical_key_order() {
        let mut entries = vec![("zeta", "last"), ("alpha", "first"), ("middle", "mid")];
        entries.sort_by_key(|(key, _value)| *key);

        let object: serde_json::Map<String, serde_json::Value> = entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), serde_json::Value::String(value.to_owned())))
            .collect();
        let json = serde_json::to_string(&serde_json::Value::Object(object)).unwrap();

        assert_eq!(json, r#"{"alpha":"first","middle":"mid","zeta":"last"}"#);
    }

    #[test]
    fn failure_bundle_manifest_plans_redacted_artifacts_without_filesystem() {
        const STEP_ELAPSED_MS: u64 = 25;
        const SCREENSHOT_BYTES: &[u8] = b"png";

        let bundle = FailureBundle {
            screenshot_png: Some(SCREENSHOT_BYTES.to_vec()),
            console_logs: vec![crate::driver::ConsoleEntry {
                level: crate::driver::ConsoleLevel::Error,
                text: "token=console-secret".to_owned(),
            }],
            page_text: Some("hello password=page-secret".to_owned()),
            dom_html: Some("<main>clean</main>".to_owned()),
            url: Some("http://localhost/?api_key=url-secret".to_owned()),
            local_storage_json: Some(r#"{"alpha":"first"}"#.to_owned()),
            app_state_json: Some(r#"{"found":true,"state":{"schemaVersion":1}}"#.to_owned()),
            app_idle_json: None,
            app_readiness_json: Some(
                r#"{"found":true,"state":{"schemaVersion":1,"generation":1}}"#.to_owned(),
            ),
            steps: vec![StepRecord {
                label: "clicked Run".to_owned(),
                elapsed_ms: STEP_ELAPSED_MS,
            }],
            error_message: "assertion failed secret=error-secret".to_owned(),
            capture_errors: vec!["dom token=capture-secret".to_owned()],
            summary_context: FailureSummaryContext {
                failure_phase: Some("test body".to_owned()),
                app_idle_pending_labels: vec!["pipeline_execution".to_owned()],
                ..Default::default()
            },
        };

        let manifest = plan_failure_bundle_artifacts(&bundle).expect("manifest should plan");
        let file_names: Vec<&str> = manifest
            .artifacts
            .iter()
            .map(|artifact| artifact.file_name.as_str())
            .collect();

        assert_eq!(
            file_names,
            vec![
                SCREENSHOT_ARTIFACT_NAME,
                CONSOLE_ARTIFACT_NAME,
                PAGE_TEXT_ARTIFACT_NAME,
                DOM_ARTIFACT_NAME,
                URL_ARTIFACT_NAME,
                LOCAL_STORAGE_ARTIFACT_NAME,
                APP_STATE_ARTIFACT_NAME,
                APP_READINESS_ARTIFACT_NAME,
                STEPS_ARTIFACT_NAME,
                SUMMARY_ARTIFACT_NAME,
            ]
        );
        assert_eq!(
            artifact_text(&manifest, PAGE_TEXT_ARTIFACT_NAME),
            format!("hello {REDACTED_ARTIFACT_TEXT}")
        );
        assert!(artifact_text(&manifest, CONSOLE_ARTIFACT_NAME).contains(REDACTED_ARTIFACT_TEXT));
        assert!(artifact_text(&manifest, APP_STATE_ARTIFACT_NAME).contains("schemaVersion"));
        assert!(artifact_text(&manifest, APP_READINESS_ARTIFACT_NAME).contains("generation"));
        assert!(artifact_text(&manifest, STEPS_ARTIFACT_NAME).contains("clicked Run"));
        assert!(artifact_text(&manifest, STEPS_ARTIFACT_NAME).contains(REDACTED_ARTIFACT_TEXT));
        let summary = artifact_text(&manifest, SUMMARY_ARTIFACT_NAME);
        assert!(summary.contains("test body"));
        assert!(summary.contains("clicked Run"));
        assert!(summary.contains(&format!("{STEP_ELAPSED_MS} ms")));
        assert!(summary.contains("pipeline_execution"));
        assert!(summary.contains(SCREENSHOT_ARTIFACT_NAME));
        assert!(summary.contains(REDACTED_ARTIFACT_TEXT));
    }

    #[test]
    fn failure_bundle_manifest_includes_bounded_preflight_context() {
        let bundle = FailureBundle {
            error_message: "pre-body setup failed".to_owned(),
            summary_context: FailureSummaryContext {
                preflight_context: Some(FailurePreflightContext {
                    app_url: "http://localhost:8090".to_owned(),
                    driver_url: "http://127.0.0.1:8234/v1".to_owned(),
                    ready_selector: ".dock-tab".to_owned(),
                    prerequisite_only: true,
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let manifest = plan_failure_bundle_artifacts(&bundle).expect("manifest should plan");
        let preflight = artifact_text(&manifest, PREFLIGHT_CONTEXT_ARTIFACT_NAME);
        let summary = artifact_text(&manifest, SUMMARY_ARTIFACT_NAME);

        assert!(preflight.contains("localhost:8090"));
        assert!(preflight.contains("prerequisiteOnly"));
        assert!(summary.contains("Preflight context"));
        assert!(summary.contains("prerequisite_only=true"));
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::function_length, reason = "the orchestration shell keeps ordered cleanup and evidence steps visible while focused tests cover each failure handoff"))]
    #[test]
    fn failure_bundle_manifest_plans_redacted_enrichment_artifacts() {
        const TIMING_ELAPSED_MS: u128 = 175;
        const RETRY_ELAPSED_MS: u128 = 250;
        const RETRY_ATTEMPT: u32 = 2;
        const RETRY_MAX_ATTEMPTS: u32 = 3;



        let bundle = FailureBundle {
            local_storage_json: Some(
                r#"{"safe-key":"visible","api_key=storage-secret":"hidden"}"#.to_owned(),
            ),
            app_idle_json: Some(
                r#"{"found":true,"state":{"isIdle":false,"pendingLabels":["render_settle"]}}"#
                    .to_owned(),
            ),
            app_readiness_json: Some(
                r#"{"found":true,"state":{"pipelineExecution":{"state":"pending"}}}"#.to_owned(),
            ),
            summary_context: FailureSummaryContext {
                failure_phase: Some("test body".to_owned()),
                timing_records: vec![crate::timing::TimingRecord::new(
                    "interaction_failure",
                    crate::timing::TimingSpanKind::Wait,
                    "wait_for_selector",
                    Some("[data-token=timing-secret]".to_owned()),
                    crate::timing::TimingOutcome::Timeout,
                    TIMING_ELAPSED_MS,
                )],
                retry_context: Some(FailureRetryContext {
                    attempt: RETRY_ATTEMPT,
                    max_attempts: RETRY_MAX_ATTEMPTS,
                    failure_class: "Timeout token=retry-secret".to_owned(),
                    elapsed_ms: RETRY_ELAPSED_MS,
                }),
                selector_contexts: vec![FailureSelectorContext {
                    source: "element_lookup".to_owned(),
                    label: "button[token=selector-secret]".to_owned(),
                    expected: "text=Run".to_owned(),
                    last_observed: Some("not found".to_owned()),
                }],
                storage_context: Some(FailureStorageContext {
                    isolation_mode: "seeded_storage".to_owned(),
                    seeded_keys: vec!["safe-key".to_owned(), "token=seed-secret".to_owned()],
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let manifest = plan_failure_bundle_artifacts(&bundle).expect("manifest should plan");
        for artifact_name in [
            APP_IDLE_ARTIFACT_NAME,
            TIMING_ARTIFACT_NAME,
            RETRY_ARTIFACT_NAME,
            SELECTOR_CONTEXT_ARTIFACT_NAME,
            STORAGE_DIFF_ARTIFACT_NAME,
            STEPS_ARTIFACT_NAME,
            SUMMARY_ARTIFACT_NAME,
        ] {
            assert!(
                manifest
                    .artifacts
                    .iter()
                    .any(|artifact| artifact.file_name == artifact_name),
                "missing enrichment artifact {artifact_name}"
            );
        }

        let combined = [
            artifact_text(&manifest, APP_IDLE_ARTIFACT_NAME),
            artifact_text(&manifest, TIMING_ARTIFACT_NAME),
            artifact_text(&manifest, RETRY_ARTIFACT_NAME),
            artifact_text(&manifest, SELECTOR_CONTEXT_ARTIFACT_NAME),
            artifact_text(&manifest, STORAGE_DIFF_ARTIFACT_NAME),
            artifact_text(&manifest, SUMMARY_ARTIFACT_NAME),
        ]
        .join("\n");
        assert!(combined.contains(REDACTED_ARTIFACT_TEXT));
        assert!(combined.contains("wait_for_selector"));
        assert!(combined.contains("seeded_storage"));
        assert!(combined.contains("safe-key"));
        for secret in [
            "timing-secret",
            "retry-secret",
            "selector-secret",
            "storage-secret",
            "seed-secret",
        ] {
            assert!(!combined.contains(secret), "enrichment leaked {secret}");
        }
    }
