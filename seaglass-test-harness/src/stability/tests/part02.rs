#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn fixture_records() -> Vec<RetryRecord> {
        let mut records = Vec::new();
        records.extend(
            build_retry_records(
                "clean_test",
                ONE_ATTEMPT,
                &[RetryAttemptFact::success(ONE_ATTEMPT, FIRST_ELAPSED_MS)],
            )
            .expect("clean records"),
        );
        records.extend(
            build_retry_records(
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
            .expect("retry pass records"),
        );
        records.extend(
            build_retry_records(
                "retry_failure_test",
                TWO_ATTEMPTS,
                &[
                    RetryAttemptFact::failure(
                        ONE_ATTEMPT,
                        RetryFailureClass::Error,
                        FIRST_ELAPSED_MS,
                    ),
                    RetryAttemptFact::failure(
                        TWO_ATTEMPTS,
                        RetryFailureClass::Panic,
                        SECOND_ELAPSED_MS,
                    ),
                ],
            )
            .expect("retry failure records"),
        );
        records
    }
