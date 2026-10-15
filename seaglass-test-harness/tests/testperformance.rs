#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Performance regression tests.
//!
//! Tests that WASM boot time stays within a configured ceiling.
//! Catches order-of-magnitude regressions early.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(smoke_boot|interaction_boot)' --run-ignored all

mod common;

fn missing_boot_duration_error() -> seaglass_test_harness::harness::HarnessError {
    seaglass_test_harness::harness::HarnessError::Driver(
        seaglass_test_harness::driver::DriverError::Other(
            "boot_duration should be set after wait_for_ready".to_owned(),
        ),
    )
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_boot_time_within_ceiling() {
    common::run_async_test(async {
        let session = common::ok_or_return!(
            seaglass_test_harness::session::SharedSession::get().await,
            "shared session"
        );
        if let Some(duration) = session.boot_duration() {
            let ceiling_secs = session.config().boot_time_ceiling_secs;
            if ceiling_secs > 0 {
                assert!(
                    duration < std::time::Duration::from_secs(ceiling_secs),
                    "Boot time {:?} exceeds ceiling {}s",
                    duration,
                    ceiling_secs
                );
            }
            // Always log boot time for visibility
            eprintln!("SharedSession boot time: {:?}", duration);
        }
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_boot_time_per_tab() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_boot_time_per_tab",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        let boot_elapsed = ctx
                            .harness
                            .boot_duration()
                            .ok_or_else(missing_boot_duration_error)?;

                        eprintln!("Per-tab boot time: {:?}", boot_elapsed);

                        ctx.harness.assert_boot_time()?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_boot_time_per_tab"
        );
    });
}
