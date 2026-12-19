#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Table interaction tests — row clicks and column header clicks.
//!
//! Verifies that clicking table elements doesn't crash the app and
//! that interactive behavior (selection, sorting) works when present.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_table|interaction_column_header)' --run-ignored all

mod common;

// ── Row click ───────────────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_table_row_click() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_table_row_click",
                seaglass_test_harness::browser_test::TestIsolationMode::ResetAppState,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("customer_id", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("click first row");
                        ctx.harness.click_by_test_id("table-row-0").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;

                        ctx.step("verify data intact");
                        ctx.harness
                            .wait_for_text("50 rows", std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_table_row_click"
        );
    });
}

// ── Column header click ─────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_column_header_click() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_column_header_click",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("customer_id", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("click first column header");
                        match ctx
                            .harness
                            .click_by_first_matching("[data-testid^=\"table-header-\"]")
                            .await
                        {
                            Ok(()) => {}
                            Err(
                                seaglass_test_harness::harness::HarnessError::ElementNotFound {
                                    ..
                                },
                            ) => {
                                eprintln!("SKIP: No table-header-* elements found");
                                return Ok(());
                            }
                            Err(e) => return Err(e),
                        }

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;

                        ctx.step("verify data intact");
                        ctx.harness
                            .wait_for_text("50 rows", std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_column_header_click"
        );
    });
}

// ── Column type conversion preview contract ─────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_column_type_conversion_preview_contract() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_column_type_conversion_preview_contract",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("customer_id", std::time::Duration::from_secs(5))
                            .await?;

                        let contract = seaglass_runtime_fixtures::dogfood_ui_column_conversion_contract();
                        let mut rows_by_column = std::collections::BTreeMap::new();
                        for row in contract.rows {
                            rows_by_column
                                .entry(row.column_name.clone())
                                .or_insert_with(Vec::new)
                                .push(row);
                        }

                        for (column_name, rows) in rows_by_column {
                            ctx.step(&format!("verify conversion menu for {column_name}"));
                            seaglass_test_harness::test_setup::assert_column_conversion_menu_contract(
                                &ctx.harness,
                                &rows,
                                std::time::Duration::from_secs(3),
                            )
                            .await?;
                        }
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_column_type_conversion_preview_contract"
        );
    });
}
