    use super::*;

    const CURRENT_SCHEMA: u32 = APP_READINESS_SCHEMA_VERSION;
    const CURRENT_GENERATION: u64 = APP_READINESS_GENERATION;
    const FUTURE_SCHEMA: u32 = APP_READINESS_SCHEMA_VERSION.saturating_add(1);
    const STALE_GENERATION: u64 = 0;
    const WAIT_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(1);

    fn readiness_response(schema_version: u32, generation: u64, state: &str) -> String {
        let payload = serde_json::json!({
            "found": true,
            "state": {
                "schemaVersion": schema_version,
                "generation": generation,
                "wasmBoot": milestone("ready"),
                "fixtureLoad": milestone("ready"),
                "pipelineExecution": milestone(state),
                "dataTableRender": milestone("ready"),
                "fileImport": milestone("ready"),
                "autosaveIdle": milestone("ready"),
                "demoEvidence": milestone("ready"),
                "errors": readiness_errors_for_state(state),
            }
        });
        payload.to_string()
    }

    fn milestone(state: &str) -> serde_json::Value {
        serde_json::json!({
            "state": state,
            "detail": format!("{state} detail"),
        })
    }

    fn readiness_errors_for_state(state: &str) -> Vec<&'static str> {
        if state == "error" {
            vec!["pipeline_execution_failed"]
        } else {
            Vec::new()
        }
    }

    #[test]
    fn parse_app_readiness_response_accepts_ready_snapshot() {
        let snapshot = parse_app_readiness_response(&readiness_response(
            CURRENT_SCHEMA,
            CURRENT_GENERATION,
            "ready",
        ))
        .expect("ready snapshot parses");

        assert_eq!(snapshot.schema_version, CURRENT_SCHEMA);
        assert_eq!(snapshot.generation, CURRENT_GENERATION);
        assert_eq!(snapshot.pipeline_execution.state, AppReadinessStatus::Ready);
        assert!(snapshot.errors.is_empty());
    }

    #[test]
    fn parse_app_readiness_response_rejects_missing_hook() {
        let error = parse_app_readiness_response(
            r#"{"found":false,"error":"missing app readiness test hook"}"#,
        )
        .expect_err("missing hook fails");

        assert!(matches!(
            error,
            HarnessError::AppReadinessUnavailable { .. }
        ));
    }

    #[test]
    fn parse_app_readiness_response_rejects_malformed_json() {
        let error = parse_app_readiness_response("not-json").expect_err("malformed json fails");

        assert!(matches!(
            error,
            HarnessError::AppReadinessUnavailable { .. }
        ));
    }

    #[test]
    fn parse_app_readiness_response_rejects_unsupported_schema() {
        let error = parse_app_readiness_response(&readiness_response(
            FUTURE_SCHEMA,
            CURRENT_GENERATION,
            "ready",
        ))
        .expect_err("future schema fails");

        assert!(matches!(
            error,
            HarnessError::AppReadinessUnsupportedVersion {
                version: FUTURE_SCHEMA
            }
        ));
    }

    #[test]
    fn parse_app_readiness_response_rejects_stale_generation() {
        let error = parse_app_readiness_response(&readiness_response(
            CURRENT_SCHEMA,
            STALE_GENERATION,
            "ready",
        ))
        .expect_err("stale generation fails");

        assert!(matches!(
            error,
            HarnessError::AppReadinessStaleGeneration {
                generation: STALE_GENERATION
            }
        ));
    }

    #[test]
    fn app_readiness_error_carries_milestone_detail() {
        let snapshot = parse_app_readiness_response(&readiness_response(
            CURRENT_SCHEMA,
            CURRENT_GENERATION,
            "error",
        ))
        .expect("error snapshot shape still parses");
        let error = app_readiness_error(AppReadinessMilestoneName::PipelineExecution, snapshot);

        assert!(matches!(
            error,
            HarnessError::AppReadinessError {
                milestone,
                detail,
                errors,
            } if milestone == "pipeline_execution"
                && detail == "error detail"
                && errors == vec!["pipeline_execution_failed".to_owned()]
        ));
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
    #[test]
    fn app_readiness_timeout_carries_last_state() {
        let snapshot = parse_app_readiness_response(&readiness_response(
            CURRENT_SCHEMA,
            CURRENT_GENERATION,
            "pending",
        ))
        .expect("pending snapshot parses");
        let error = app_readiness_timeout_error(
            WAIT_TIMEOUT,
            AppReadinessMilestoneName::PipelineExecution,
            Some(snapshot),
        );

        assert!(matches!(
            error,
            HarnessError::AppReadinessTimeout {
                milestone,
                last_state: Some(last_state),
                errors,
                ..
            } if milestone == "pipeline_execution"
                && last_state.contains("Pending")
                && errors.is_empty()
        ));
    }
