async fn run_browser_test_attempt<F>(
    test_name: &str,
    isolation: TestIsolationMode,
    config: &crate::config::TestConfig,
    body: &F,
    attempt_metadata: Option<AttemptMetadata>,
) -> Result<(), crate::harness::HarnessError>
where
    F: for<'a> Fn(
        &'a BrowserTestContext<crate::drivers::omp::OmpDriver>,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), crate::harness::HarnessError>> + 'a>>,
{
    let setup_started = seaglass_test_time::merge_instant();
    let setup_result = setup_browser_harness(config).await;
    let setup_outcome = timing_outcome_for_result(&setup_result);
    record_lifecycle_timing(test_name, "setup", setup_started, setup_outcome);
    let harness = setup_result?;
    run_test_with_harness_internal(test_name, isolation, harness, attempt_metadata, |ctx| {
        body(ctx)
    })
    .await
}

async fn setup_browser_harness(
    config: &crate::config::TestConfig,
) -> Result<crate::harness::WebTestHarness<crate::drivers::omp::OmpDriver>, crate::harness::HarnessError> {
    let driver = crate::drivers::omp::OmpDriver::new(&config.driver_url).map_err(crate::harness::HarnessError::Driver)?;
    driver.health_check().await.map_err(crate::harness::HarnessError::Driver)?;
    crate::harness::WebTestHarness::new(driver, config.clone()).await
}

/// Core wrapper logic, generic over the driver.
///
/// 1. Applies the requested isolation mode
/// 2. Waits for app readiness
/// 3. Runs the test body
/// 4. On failure or panic, captures a failure artifact bundle
/// 5. Always tears down the tab before returning
/// 6. If body passes but teardown fails, reports the teardown error
///
/// Tests should NOT call `teardown()` inside the body — the wrapper handles it.
pub async fn run_test_with_harness<D, F>(
    test_name: &str,
    isolation: TestIsolationMode,
    harness: crate::harness::WebTestHarness<D>,
    body: F,
) -> Result<(), crate::harness::HarnessError>
where
    D: BrowserDriver,
    F: for<'a> FnOnce(
        &'a BrowserTestContext<D>,
    )
        -> std::pin::Pin<Box<dyn Future<Output = Result<(), crate::harness::HarnessError>> + 'a>>,
{
    run_test_with_harness_internal(test_name, isolation, harness, None, body).await
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::function_length, reason = "the orchestration shell keeps ordered cleanup and evidence steps visible while focused tests cover each failure handoff"))]
async fn run_test_with_harness_internal<D, F>(
    test_name: &str,
    isolation: TestIsolationMode,
    mut harness: crate::harness::WebTestHarness<D>,
    attempt_metadata: Option<AttemptMetadata>,
    body: F,
) -> Result<(), crate::harness::HarnessError>
where
    D: BrowserDriver,
    F: for<'a> FnOnce(
        &'a BrowserTestContext<D>,
    )
        -> std::pin::Pin<Box<dyn Future<Output = Result<(), crate::harness::HarnessError>> + 'a>>,
{
    debug_assert!(!test_name.trim().is_empty());
    debug_assert!(!test_name.contains('/'));
    debug_assert!(!test_name.contains('\\'));
    harness.enable_timing(test_name);

    let pre_body_result = apply_pre_body_setup(test_name, &mut harness, &isolation).await;
    if let Err(error) = pre_body_result {
        capture_failure_artifact(
            test_name,
            &harness,
            &[],
            &error,
            FailureCaptureContext {
                failure_phase: FAILURE_PHASE_PRE_BODY_SETUP,
                isolation: &isolation,
                attempt_metadata,
            },
        )
        .await;
        let teardown_started = seaglass_test_time::merge_instant();
        let teardown_result = harness.teardown().await;
        record_lifecycle_result(test_name, "teardown", teardown_started, &teardown_result);
        if let Err(teardown_error) = teardown_result {
            tracing::warn!(error = %teardown_error, test_name, "teardown also failed");
        }
        return Err(error);
    }

    let ctx = BrowserTestContext {
        harness,
        steps: std::cell::RefCell::new(Vec::new()),
        start: seaglass_test_time::merge_instant(),
    };

    ctx.step("harness ready");

    // Run the test body, catching panics so teardown still happens.
    let body_started = seaglass_test_time::merge_instant();
    let (result, body_outcome) = {
        use futures_util::FutureExt;
        match std::panic::AssertUnwindSafe(body(&ctx)).catch_unwind().await {
            Ok(inner) => {
                let outcome = timing_outcome_for_result(&inner);
                (inner, outcome)
            }
            Err(panic_payload) => {
                let msg = panic_payload_to_string(panic_payload);
                (
                    Err(crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(msg))),
                    crate::timing::TimingOutcome::Panic,
                )
            }
        }
    };
    record_lifecycle_timing(test_name, "body", body_started, body_outcome);

    // On failure, capture artifact bundle before teardown
    if let Err(ref err) = result {
        let steps = ctx.steps_snapshot();
        capture_failure_artifact(
            test_name,
            &ctx.harness,
            &steps,
            err,
            FailureCaptureContext {
                failure_phase: FAILURE_PHASE_TEST_BODY,
                isolation: &isolation,
                attempt_metadata,
            },
        )
        .await;
    }

    // Always teardown
    let teardown_started = seaglass_test_time::merge_instant();
    let teardown_result = ctx.harness.teardown().await;
    record_lifecycle_result(test_name, "teardown", teardown_started, &teardown_result);

    // If body succeeded but teardown failed, report the teardown error.
    // If body failed, report the body error (teardown failure is secondary).
    match (&result, teardown_result) {
        (Ok(()), Err(e)) => {
            tracing::error!(error = %e, test_name, "teardown failed after passing test");
            Err(e)
        }
        (Err(_), Err(e)) => {
            tracing::warn!(error = %e, test_name, "teardown also failed");
            result
        }
        _ => result,
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
async fn apply_pre_body_setup<D: BrowserDriver>(
    test_name: &str,
    harness: &mut crate::harness::WebTestHarness<D>,
    isolation: &TestIsolationMode,
) -> Result<(), crate::harness::HarnessError> {
    // Apply storage isolation before readiness, then app-level reset hooks after readiness.
    let isolation_started = seaglass_test_time::merge_instant();
    let isolation_result = apply_pre_ready_isolation(harness, isolation).await;
    record_lifecycle_result(test_name, "isolation", isolation_started, &isolation_result);
    isolation_result?;

    let readiness_started = seaglass_test_time::merge_instant();
    let readiness_result = harness.wait_for_ready().await;
    record_lifecycle_result(test_name, "readiness", readiness_started, &readiness_result);
    readiness_result?;

    let post_isolation_started = seaglass_test_time::merge_instant();
    let post_isolation_result = apply_post_ready_isolation(harness, isolation).await;
    record_lifecycle_result(
        test_name,
        "post_ready_isolation",
        post_isolation_started,
        &post_isolation_result,
    );
    post_isolation_result?;

    let view_started = seaglass_test_time::merge_instant();
    let view_result = normalize_data_table_view(harness).await;
    record_lifecycle_result(
        test_name,
        "data_table_view_normalization",
        view_started,
        &view_result,
    );
    view_result?;

    Ok(())
}

#[derive(Clone, Copy)]
struct FailureCaptureContext<'a> {
    failure_phase: &'a str,
    isolation: &'a TestIsolationMode,
    attempt_metadata: Option<AttemptMetadata>,
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
async fn capture_failure_artifact<D: BrowserDriver>(
    test_name: &str,
    harness: &crate::harness::WebTestHarness<D>,
    steps: &[crate::artifact_owner::StepRecord],
    error: &crate::harness::HarnessError,
    context: FailureCaptureContext<'_>,
) {
    let failure_started = seaglass_test_time::merge_instant();
    let error_message = format!("{error}");
    let artifact_dir = resolve_artifact_dir();
    let summary_context = failure_summary_context(error, harness, context);
    let bundle = crate::artifact_owner::FailureBundle::collect_with_summary_context(
        harness,
        steps,
        &error_message,
        summary_context,
    )
    .await;
    let artifact_result = bundle
        .write_to_disk(&artifact_dir, test_name)
        .map_err(crate::harness::HarnessError::Io);
    record_lifecycle_result(
        test_name,
        "failure_artifact",
        failure_started,
        &artifact_result,
    );
    if let Err(io_err) = artifact_result {
        tracing::warn!(error = %io_err, "failed to write failure bundle");
    }
}

fn failure_summary_context<D: BrowserDriver>(
    error: &crate::harness::HarnessError,
    harness: &crate::harness::WebTestHarness<D>,
    context: FailureCaptureContext<'_>,
) -> crate::artifact_owner::FailureSummaryContext {
    crate::artifact_owner::FailureSummaryContext {
        failure_phase: Some(context.failure_phase.to_owned()),
        app_idle_pending_labels: app_idle_pending_labels(error),
        timing_records: harness.timing_records_snapshot(),
        retry_context: context
            .attempt_metadata
            .map(|metadata| retry_context_for_error(error, metadata)),
        selector_contexts: selector_contexts_for_error(error),
        storage_context: storage_context_for_isolation(context.isolation),
        preflight_context: Some(preflight_context_for_harness(harness)),
    }
}
