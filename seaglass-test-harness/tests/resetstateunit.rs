#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Unit tests for E2E app state reset hooks and wrapper isolation mode.

const EXPECTED_NODE_COUNT: u64 = 2;
const EXPECTED_TRANSFORMATION_COUNT: u64 = 0;
const EXPECTED_CLOSED_TABS: usize = 1;

const RESET_OK_RESPONSE: &str = r#"{"found":true,"state":{"ok":true,"nodeCount":2,"transformationCount":0,"canUndo":false,"canRedo":false}}"#;
const RESET_MISSING_HOOK_RESPONSE: &str =
    r#"{"found":false,"error":"missing app state reset test hook"}"#;
const RESET_FAILED_RESPONSE: &str = r#"{"found":true,"state":{"ok":false,"nodeCount":0,"transformationCount":0,"canUndo":false,"canRedo":false,"error":"reset denied"}}"#;
const IDLE_OK_RESPONSE: &str = r#"{"found":true,"state":{"isIdle":true,"pendingTotal":0,"pendingPipelineExecution":0,"pendingFileImport":0,"pendingCommandApplication":0,"pendingRenderSettle":0,"pendingLabels":[]}}"#;
const READY_SELECTOR_RESPONSE: &str = "true";
const NORMALIZE_VIEW_RESPONSE: &str = "null";

fn fail_test(message: impl std::fmt::Display) -> ! {
    assert!(false, "{message}");
    std::process::abort();
}

fn run_async_test<F>(future: F)
where
    F: std::future::Future<Output = ()>,
{
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => fail_test(format!("tokio runtime build failed: {error}")),
    };
    runtime.block_on(future);
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because the generic test helper formats structured failures and drops Result values"
    )
)]
fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => fail_test(format!("{context}: {error}")),
    }
}

fn default_config() -> seaglass_test_harness::config::TestConfig {
    must_ok(
        seaglass_test_harness::config::load_test_config(None),
        "default config",
    )
}

async fn harness(
    driver: seaglass_test_harness::drivers::mock::MockDriver,
) -> seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::mock::MockDriver>
{
    must_ok(
        seaglass_test_harness::harness::WebTestHarness::new(driver, default_config()).await,
        "harness creation",
    )
}

#[test]
fn reset_app_state_returns_structured_snapshot() {
    run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_js_result(RESET_OK_RESPONSE);
        let h = harness(driver).await;
        let state = must_ok(h.reset_app_state().await, "reset app state");

        assert!(state.ok);
        assert_eq!(state.node_count, EXPECTED_NODE_COUNT);
        assert_eq!(state.transformation_count, EXPECTED_TRANSFORMATION_COUNT);
        assert!(!state.can_undo);
        assert!(!state.can_redo);
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn reset_app_state_reports_missing_hook() {
    run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_js_result(RESET_MISSING_HOOK_RESPONSE);
        let h = harness(driver).await;

        let err = h.reset_app_state().await.unwrap_err();
        assert!(
            matches!(
                err,
                seaglass_test_harness::harness::HarnessError::AppStateResetUnavailable { .. }
            ),
            "expected unavailable reset hook, got {err}"
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn reset_app_state_reports_hook_failure() {
    run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_js_result(RESET_FAILED_RESPONSE);
        let h = harness(driver).await;

        let err = h.reset_app_state().await.unwrap_err();
        assert!(
            matches!(
                err,
                seaglass_test_harness::harness::HarnessError::AppStateResetFailed { .. }
            ),
            "expected reset hook failure, got {err}"
        );
        assert!(err.to_string().contains("reset denied"));
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn wrapper_reset_app_state_mode_supports_repeated_reuse_resets() {
    run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_text("ready page")
            .with_js_result(READY_SELECTOR_RESPONSE)
            .with_js_result(RESET_OK_RESPONSE)
            .with_js_result(IDLE_OK_RESPONSE)
            .with_js_result(NORMALIZE_VIEW_RESPONSE)
            .with_js_result(RESET_OK_RESPONSE)
            .with_js_result(RESET_OK_RESPONSE);
        let h = must_ok(
            seaglass_test_harness::harness::WebTestHarness::new(driver.clone(), default_config())
                .await,
            "harness",
        );

        let result = seaglass_test_harness::browser_test::run_test_with_harness(
            "wrapper_reset_reuse",
            seaglass_test_harness::browser_test::TestIsolationMode::ResetAppState,
            h,
            |ctx| {
                Box::pin(async move {
                    ctx.step("compatible workflow one");
                    let first = ctx.harness.reset_app_state().await?;
                    assert!(first.ok);
                    assert!(!first.can_undo);

                    ctx.step("compatible workflow two");
                    let second = ctx.harness.reset_app_state().await?;
                    assert!(second.ok);
                    assert!(!second.can_redo);
                    Ok(())
                })
            },
        )
        .await;

        assert!(result.is_ok(), "resettable wrapper should pass: {result:?}");
        assert_eq!(
            driver.tabs_closed().len(),
            EXPECTED_CLOSED_TABS,
            "tab should be reused then closed once"
        );
    });
}
