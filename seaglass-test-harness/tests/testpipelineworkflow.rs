#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Pipeline workflow tests — end-to-end coverage for the core user workflow.
//!
//! Tests adding transformations, applying them, and verifying output data changes.
//! These are the highest-value tests: the app's primary purpose had zero E2E
//! validation beyond "clicking Apply doesn't crash."
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_.*transform)' --run-ignored all

mod common;

// ── Add a transformation ────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_add_transformation() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_add_transformation",
                seaglass_test_harness::browser_test::TestIsolationMode::ResetAppState,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        seaglass_test_harness::test_setup::wait_for_sample_data(&ctx.harness)
                            .await?;

                        ctx.step("add UpperCase(name)");
                        seaglass_test_harness::test_setup::add_uppercase_name_transformation(
                            &ctx.harness,
                        )
                        .await?;

                        ctx.step("verify transformation appeared");
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_add_transformation"
        );
    });
}

// ── SearchableSelect input readback via helper ─────────────────
//
// Read back the SearchableSelect nested input through `input_value_by_test_id`
// after selecting a transformation.

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_searchable_select_readback() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_searchable_select_readback",
                seaglass_test_harness::browser_test::TestIsolationMode::ResetAppState,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        seaglass_test_harness::test_setup::wait_for_sample_data(&ctx.harness)
                            .await?;

                        ctx.step("select UpperCase transformation");
                        seaglass_test_harness::test_setup::select_transformation(
                            &ctx.harness,
                            "UpperCase",
                        )
                        .await?;

                        ctx.step("read back input value via helper");
                        let selected = ctx
                            .harness
                            .input_value_by_test_id("transform-type-select")
                            .await?;
                        assert_eq!(
                            selected, "UpperCase",
                            "input_value_by_test_id should read back the selected transformation"
                        );

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(1))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_searchable_select_readback"
        );
    });
}

// ── Apply transformation and verify data changed ────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_apply_transformation_changes_data() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_apply_transformation_changes_data",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        seaglass_test_harness::test_setup::wait_for_sample_data(&ctx.harness)
                            .await?;

                        ctx.step("verify mixed case before transform");
                        ctx.harness.assert_text_contains("Alice").await?;
                        let text_before = ctx.harness.page_text().await?;
                        assert!(
                            !text_before.contains("ALICE"),
                            "Before transform, 'ALICE' (all-caps) should not appear"
                        );

                        ctx.step("add UpperCase(name)");
                        seaglass_test_harness::test_setup::add_uppercase_name_transformation(
                            &ctx.harness,
                        )
                        .await?;

                        ctx.step("click Apply");
                        ctx.harness.click_by_test_id("apply-button").await?;
                        ctx.harness
                            .wait_for_app_idle(std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("verify data uppercased");
                        ctx.harness
                            .wait_for_text("ALICE", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("verify mixed-case 'Alice' is gone");
                        ctx.harness
                            .wait_for_text_absent("Alice", std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("verify row count unchanged");
                        ctx.harness
                            .wait_for_text("50 rows", std::time::Duration::from_secs(3))
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_apply_transformation_changes_data"
        );
    });
}

// ── Remove a transformation ─────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_remove_transformation() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_remove_transformation",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        seaglass_test_harness::test_setup::wait_for_sample_data(&ctx.harness)
                            .await?;

                        ctx.step("add transformation");
                        seaglass_test_harness::test_setup::add_uppercase_name_transformation(
                            &ctx.harness,
                        )
                        .await?;

                        ctx.step("scroll remove button into view");
                        ctx.harness
                            .scroll_into_view_by_test_id("transform-remove-button")
                            .await?;

                        ctx.step("click remove");
                        ctx.harness
                            .click_by_test_id("transform-remove-button")
                            .await?;

                        ctx.step("verify list empty");
                        ctx.harness
                            .wait_for_text("Active (0)", std::time::Duration::from_secs(3))
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_remove_transformation"
        );
    });
}
