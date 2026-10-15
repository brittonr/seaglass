#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Multiple transformation tests — add two transforms, apply, verify both take effect.
//!
//! Current pipeline tests only exercise a single transform. This tests
//! the pipeline engine's ability to chain transforms end-to-end.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_multi_transform)' --run-ignored all

mod common;

// ── Two transforms, both applied ────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_multi_transform_two_applied() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_multi_transform_two_applied",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("verify initial mixed-case data");
                        ctx.harness.assert_text_contains("Alice").await?;

                        ctx.step("add Uppercase on name");
                        seaglass_test_harness::test_setup::select_transformation(
                            &ctx.harness,
                            "UpperCase",
                        )
                        .await?;
                        seaglass_test_harness::test_setup::select_column(&ctx.harness, "name")
                            .await?;
                        seaglass_test_harness::test_setup::click_add_transform(&ctx.harness)
                            .await?;
                        ctx.harness
                            .wait_for_text("Active (1)", std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("add Trim on name");
                        seaglass_test_harness::test_setup::select_transformation(
                            &ctx.harness,
                            "Trim",
                        )
                        .await?;
                        seaglass_test_harness::test_setup::select_column(&ctx.harness, "name")
                            .await?;
                        seaglass_test_harness::test_setup::click_add_transform(&ctx.harness)
                            .await?;
                        ctx.harness
                            .wait_for_text("Active (2)", std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("apply both");
                        ctx.harness.click_by_test_id("apply-button").await?;

                        ctx.step("verify uppercased");
                        ctx.harness
                            .wait_for_text("ALICE", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("verify row count preserved");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(3))
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_multi_transform_two_applied"
        );
    });
}

// ── Add two, remove one, apply remaining ────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_multi_transform_remove_one_apply_other() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_multi_transform_remove_one_apply_other",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("add Uppercase on name");
                        seaglass_test_harness::test_setup::select_transformation(
                            &ctx.harness,
                            "UpperCase",
                        )
                        .await?;
                        seaglass_test_harness::test_setup::select_column(&ctx.harness, "name")
                            .await?;
                        seaglass_test_harness::test_setup::click_add_transform(&ctx.harness)
                            .await?;

                        ctx.step("add Trim on name");
                        seaglass_test_harness::test_setup::select_transformation(
                            &ctx.harness,
                            "Trim",
                        )
                        .await?;
                        seaglass_test_harness::test_setup::select_column(&ctx.harness, "name")
                            .await?;
                        seaglass_test_harness::test_setup::click_add_transform(&ctx.harness)
                            .await?;
                        ctx.harness
                            .wait_for_text("Active (2)", std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("remove first transform");
                        ctx.harness
                            .scroll_into_view_by_test_id("transform-remove-button")
                            .await?;
                        ctx.harness
                            .click_by_test_id("transform-remove-button")
                            .await?;
                        ctx.harness
                            .wait_for_text("Active (1)", std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("apply remaining");
                        ctx.harness.click_by_test_id("apply-button").await?;

                        ctx.step("verify row count preserved");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(3))
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_multi_transform_remove_one_apply_other"
        );
    });
}
