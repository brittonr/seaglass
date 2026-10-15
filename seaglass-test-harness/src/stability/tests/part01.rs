use super::*;

    const FIRST_ELAPSED_MS: u128 = 10;
    const SECOND_ELAPSED_MS: u128 = 20;
    const THIRD_ELAPSED_MS: u128 = 30;
    const ONE_ATTEMPT: u32 = 1;
    const TWO_ATTEMPTS: u32 = 2;
    const THREE_ATTEMPTS: u32 = 3;
    const ZERO_BUDGET: u32 = 0;
    const ONE_BUDGET: u32 = 1;

    #[test]
    fn builds_first_pass_retry_record() {
        let records = build_retry_records(
            "clean_test",
            ONE_ATTEMPT,
            &[RetryAttemptFact::success(ONE_ATTEMPT, FIRST_ELAPSED_MS)],
        )
        .expect("first pass record builds");

        assert_eq!(records.len(), 1);
        assert_eq!(records[0].test_name, "clean_test");
        assert_eq!(records[0].outcome, RetryOutcome::Success);
        assert_eq!(records[0].failure_class, None);
        assert_eq!(records[0].final_status, RetryFinalStatus::FirstPass);
    }

    #[test]
    fn builds_retry_pass_records() {
        let records = build_retry_records(
            "retry_pass_test",
            TWO_ATTEMPTS,
            &[
                RetryAttemptFact::failure(
                    ONE_ATTEMPT,
                    RetryFailureClass::Timeout,
                    FIRST_ELAPSED_MS,
                ),
                RetryAttemptFact::success(TWO_ATTEMPTS, SECOND_ELAPSED_MS),
            ],
        )
        .expect("retry pass records build");

        assert_eq!(
            records.len(),
            usize::try_from(TWO_ATTEMPTS).unwrap_or(usize::MAX)
        );
        assert_eq!(records[0].failure_class, Some(RetryFailureClass::Timeout));
        assert_eq!(records[1].outcome, RetryOutcome::Success);
        assert!(
            records
                .iter()
                .all(|record| record.final_status == RetryFinalStatus::RetryPass)
        );
    }

    #[test]
    fn builds_retry_exhausted_records() {
        let records = build_retry_records(
            "retry_failure_test",
            TWO_ATTEMPTS,
            &[
                RetryAttemptFact::failure(ONE_ATTEMPT, RetryFailureClass::Error, FIRST_ELAPSED_MS),
                RetryAttemptFact::failure(
                    TWO_ATTEMPTS,
                    RetryFailureClass::Panic,
                    SECOND_ELAPSED_MS,
                ),
            ],
        )
        .expect("retry exhausted records build");

        assert_eq!(
            records.len(),
            usize::try_from(TWO_ATTEMPTS).unwrap_or(usize::MAX)
        );
        assert!(
            records
                .iter()
                .all(|record| record.final_status == RetryFinalStatus::RetryExhausted)
        );
    }

    #[test]
    fn report_sorts_retry_debt_and_counts_classes() {
        let records = fixture_records();
        let report = flake_report(
            &records,
            FlakeBudget::new(
                FlakeBudgetMode::Advisory,
                ZERO_BUDGET,
                ZERO_BUDGET,
                ZERO_BUDGET,
                ZERO_BUDGET,
            ),
        );

        assert_eq!(report.summary.first_pass_tests, 1);
        assert_eq!(report.summary.retry_pass_tests, 1);
        assert_eq!(report.summary.retry_failure_tests, 1);
        assert_eq!(report.summary.timeout_failures, 1);
        assert_eq!(report.summary.error_failures, 1);
        assert_eq!(report.summary.panic_failures, 1);
        assert_eq!(report.tests[0].test_name, "retry_failure_test");
        assert!(
            report.budget.gate_pass,
            "advisory budgets must not fail the gate"
        );
    }

    #[test]
    fn enforcing_budget_within_limits_passes() {
        let records = fixture_records();
        let report = flake_report(
            &records,
            FlakeBudget::new(
                FlakeBudgetMode::Enforcing,
                ONE_BUDGET,
                ONE_BUDGET,
                ONE_BUDGET,
                ONE_BUDGET,
            ),
        );

        assert!(report.budget.gate_pass);
        assert!(report.budget.violations.is_empty());
    }

    #[test]
    fn enforcing_budget_exceeded_fails() {
        let records = fixture_records();
        let report = flake_report(
            &records,
            FlakeBudget::new(
                FlakeBudgetMode::Enforcing,
                ZERO_BUDGET,
                ZERO_BUDGET,
                ZERO_BUDGET,
                ZERO_BUDGET,
            ),
        );

        assert!(!report.budget.gate_pass);
        assert_eq!(report.budget.violations.len(), 4);
        assert_eq!(report.budget.violations[0].metric, METRIC_RETRY_PASS);
    }

    #[test]
    fn render_report_distinguishes_advisory_and_enforcing() {
        let records = fixture_records();
        let report = flake_report(
            &records,
            FlakeBudget::new(
                FlakeBudgetMode::Advisory,
                ZERO_BUDGET,
                ZERO_BUDGET,
                ZERO_BUDGET,
                ZERO_BUDGET,
            ),
        );
        let rendered = render_flake_report(&report);

        assert!(rendered.contains("budget_mode: advisory"));
        assert!(rendered.contains("budget_status: pass"));
        assert!(rendered.contains("status: retry_pass"));
        assert!(rendered.contains("status: retry_exhausted"));
    }

    #[test]
    fn rejects_malformed_retry_record_json() {
        let error = parse_retry_record_json_line("{", 1).expect_err("malformed JSON must fail");

        assert!(matches!(error, RetryEvidenceError::MalformedRecord { .. }));
    }

    #[test]
    fn rejects_missing_attempt_count() {
        let json = r#"{
            "schema_version":1,
            "test_name":"missing_attempt",
            "max_attempts":1,
            "outcome":"success",
            "elapsed_ms":10,
            "final_status":"first_pass"
        }"#;
        let error = parse_retry_record_json_line(json, 1).expect_err("missing attempt must fail");

        assert!(matches!(error, RetryEvidenceError::MalformedRecord { .. }));
    }

    #[test]
    fn rejects_unsupported_outcome() {
        let json = r#"{
            "schema_version":1,
            "test_name":"bad_outcome",
            "attempt":1,
            "max_attempts":1,
            "outcome":"maybe",
            "elapsed_ms":10,
            "final_status":"first_pass"
        }"#;
        let error =
            parse_retry_record_json_line(json, 1).expect_err("unsupported outcome must fail");

        assert!(matches!(error, RetryEvidenceError::MalformedRecord { .. }));
    }

    #[test]
    fn rejects_failure_without_class() {
        let json = r#"{
            "schema_version":1,
            "test_name":"missing_class",
            "attempt":1,
            "max_attempts":1,
            "outcome":"failure",
            "elapsed_ms":10,
            "final_status":"retry_exhausted"
        }"#;
        let error = parse_retry_record_json_line(json, 1).expect_err("missing class must fail");

        assert!(matches!(
            error,
            RetryEvidenceError::MissingFailureClass { .. }
        ));
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
    #[test]
    fn append_and_read_retry_records_round_trip() {
        let temp_dir = tempfile::tempdir().expect("temp dir");
        let path = temp_dir.path().join("nested/retries.jsonl");
        let records = build_retry_records(
            "round_trip_test",
            THREE_ATTEMPTS,
            &[
                RetryAttemptFact::failure(
                    ONE_ATTEMPT,
                    RetryFailureClass::Timeout,
                    FIRST_ELAPSED_MS,
                ),
                RetryAttemptFact::failure(
                    TWO_ATTEMPTS,
                    RetryFailureClass::Error,
                    SECOND_ELAPSED_MS,
                ),
                RetryAttemptFact::success(THREE_ATTEMPTS, THIRD_ELAPSED_MS),
            ],
        )
        .expect("records build");

        append_retry_records(&path, &records).expect("records append");
        let read_back = read_retry_records(&path).expect("records read");

        assert_eq!(read_back, records);
    }
