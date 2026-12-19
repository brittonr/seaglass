#[test]
#[ignore = "requires OMP Eval browser rail"]
fn visual_post_apply() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "visual_post_apply",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("50 rows", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("apply pipeline");
                        seaglass_test_harness::test_setup::apply_current_pipeline(&ctx.harness)
                            .await?;
                        clear_visual_hover_state(&ctx.harness).await?;

                        ctx.step("prepare and capture");
                        ctx.harness.prepare_visual_capture().await?;
                        ctx.harness.assert_visual_match("post_apply").await?;

                        Ok(())
                    })
                },
            )
            .await,
            "visual_post_apply"
        );
    });
}
