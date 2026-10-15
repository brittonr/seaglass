#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Command palette tests — Ctrl+K to open, search, dismiss, execute.
//!
//! Uses `run_browser_test` for managed lifecycle. Keyboard dispatch goes
//! through `dispatch_keyboard_shortcut` in test_setup (approved helper).

mod common;

const COMMAND_PALETTE_INPUT_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
const COMMAND_PALETTE_DISMISS_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
const COMMAND_PALETTE_ITEM_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
const NO_PANIC_WAIT: std::time::Duration = std::time::Duration::from_secs(2);
const COMMAND_PALETTE_TRIGGER_KEY: &str = "/";
const COMMAND_PALETTE_TRIGGER_CODE: &str = "Slash";
const ESCAPE_KEY: &str = "Escape";

fn command_palette_shortcut() -> seaglass_test_harness::test_setup::KeyboardShortcut<'static> {
    seaglass_test_harness::test_setup::KeyboardShortcut {
        key: COMMAND_PALETTE_TRIGGER_KEY,
        code: COMMAND_PALETTE_TRIGGER_CODE,
        modifiers: seaglass_test_harness::test_setup::ShortcutModifiers {
            is_ctrl_pressed: true,
            is_shift_pressed: false,
            is_alt_pressed: false,
        },
    }
}

async fn dismiss_palette(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    harness.dispatch_shortcut(ESCAPE_KEY, &[]).await
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_command_palette_open_and_dismiss() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_command_palette_open_and_dismiss",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("open palette via Ctrl+/");
                        seaglass_test_harness::test_setup::open_command_palette(&ctx.harness)
                            .await?;

                        ctx.harness
                            .wait_for_selector(
                                "[data-testid='command-palette-input']",
                                COMMAND_PALETTE_INPUT_WAIT,
                            )
                            .await?;

                        ctx.step("dismiss with Escape");
                        dismiss_palette(&ctx.harness).await?;
                        ctx.harness
                            .wait_for_selector_absent(
                                "[data-testid='command-palette']",
                                COMMAND_PALETTE_DISMISS_WAIT,
                            )
                            .await?;

                        ctx.harness.wait_for_no_panic(NO_PANIC_WAIT).await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_command_palette_open_and_dismiss"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_command_palette_search() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_command_palette_search",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("open palette");
                        seaglass_test_harness::test_setup::open_command_palette(&ctx.harness)
                            .await?;

                        ctx.step("type search term");
                        ctx.harness
                            .fill_input("command-palette-input", "undo")
                            .await?;
                        ctx.harness
                            .wait_for_test_id(
                                "command-palette-item-undo",
                                COMMAND_PALETTE_ITEM_WAIT,
                            )
                            .await?;

                        let palette_text = ctx.harness.text_by_test_id("command-palette").await?;
                        assert!(
                            !palette_text.is_empty(),
                            "command palette should have content after search"
                        );

                        ctx.step("dismiss palette");
                        dismiss_palette(&ctx.harness).await?;
                        ctx.harness.wait_for_no_panic(NO_PANIC_WAIT).await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_command_palette_search"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_command_palette_double_open() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_command_palette_double_open",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("open palette twice rapidly");
                        seaglass_test_harness::test_setup::open_command_palette(&ctx.harness)
                            .await?;

                        seaglass_test_harness::test_setup::dispatch_keyboard_shortcut(
                            &ctx.harness,
                            command_palette_shortcut(),
                        )
                        .await?;

                        ctx.harness.wait_for_no_panic(NO_PANIC_WAIT).await?;

                        ctx.step("dismiss");
                        dismiss_palette(&ctx.harness).await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_command_palette_double_open"
        );
    });
}
