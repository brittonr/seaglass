#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Pipeline interaction coverage — add, connect, delete, and no-op delete.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_pipeline_)' --run-ignored all

mod common;

const FLOW_NODE_SELECTOR: &str = "[data-testid^=\"flow-node-\"]";
const FLOW_EDGE_SELECTOR: &str = "[data-testid^=\"flow-edge-\"]";
const DELETE_NODE_COMMAND_ITEM_TEST_ID: &str = "command-palette-item-delete_node";
const COMMAND_PALETTE_INPUT_TEST_ID: &str = "command-palette-input";
const DELETE_SELECTED_NODE_QUERY: &str = "Delete Selected Node";
const FIRST_FLOW_NODE_INDEX: usize = 0;
const SECOND_FLOW_NODE_INDEX: usize = 1;
const EMPTY_NODE_COUNT: u32 = 0;
const ONE_NODE_COUNT: u32 = 1;
const ONE_EDGE_COUNT: u32 = 1;

async fn reset_to_empty_flow(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    seaglass_test_harness::test_setup::run_command_palette_command(
        harness,
        seaglass_test_harness::test_setup::CommandPaletteCommand {
            query: "New Pipeline",
            item_test_id: "command-palette-item-new_pipeline",
        },
    )
    .await?;
    seaglass_test_harness::test_setup::switch_to_flow_view(harness).await?;
    seaglass_test_harness::test_setup::wait_for_selector_count_at_most(
        harness,
        FLOW_NODE_SELECTOR,
        EMPTY_NODE_COUNT,
        seaglass_test_harness::wait_profiles::FLOW_DELETE,
    )
    .await
}

async fn add_pipeline_node(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    seaglass_test_harness::test_setup::click_menu_item(
        harness,
        seaglass_test_harness::test_setup::MenuItemTarget {
            menu_test_id: "pipeline-menu",
            item_test_id: "pipeline-add-node-button",
        },
    )
    .await
}

async fn switch_to_populated_flow(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<u32, seaglass_test_harness::harness::HarnessError> {
    seaglass_test_harness::test_setup::switch_to_flow_view(harness).await?;
    seaglass_test_harness::test_setup::wait_for_selector_count_at_least(
        harness,
        FLOW_NODE_SELECTOR,
        ONE_NODE_COUNT,
        seaglass_test_harness::wait_profiles::FLOW_NODE_CREATE,
    )
    .await?;
    harness.element_count(FLOW_NODE_SELECTOR).await
}

fn count_after_add(node_count: u32) -> u32 {
    node_count.saturating_add(ONE_NODE_COUNT)
}

fn count_after_delete(node_count: u32) -> u32 {
    debug_assert!(node_count >= ONE_NODE_COUNT);
    node_count.saturating_sub(ONE_NODE_COUNT)
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_pipeline_add_node() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_pipeline_add_node",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to populated flow view");
                        let initial_node_count = switch_to_populated_flow(&ctx.harness).await?;
                        let expected_node_count = count_after_add(initial_node_count);

                        ctx.step("add node from pipeline menu");
                        add_pipeline_node(&ctx.harness).await?;
                        seaglass_test_harness::test_setup::wait_for_selector_count_at_least(
                            &ctx.harness,
                            FLOW_NODE_SELECTOR,
                            expected_node_count,
                            seaglass_test_harness::wait_profiles::FLOW_NODE_CREATE,
                        )
                        .await?;

                        let node_count = ctx.harness.element_count(FLOW_NODE_SELECTOR).await?;
                        assert_eq!(
                            node_count, expected_node_count,
                            "pipeline menu add should add exactly one flow node"
                        );
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::SHORT_NEGATIVE)
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_pipeline_add_node"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_pipeline_connect_nodes() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_pipeline_connect_nodes",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("start from existing node and add a target node");
                        let initial_node_count = switch_to_populated_flow(&ctx.harness).await?;
                        let expected_node_count = count_after_add(initial_node_count);
                        add_pipeline_node(&ctx.harness).await?;
                        seaglass_test_harness::test_setup::wait_for_selector_count_at_least(
                            &ctx.harness,
                            FLOW_NODE_SELECTOR,
                            expected_node_count,
                            seaglass_test_harness::wait_profiles::FLOW_NODE_CREATE,
                        )
                        .await?;

                        ctx.step("connect first node to second node");
                        seaglass_test_harness::test_setup::connect_flow_nodes(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::FlowConnectionTarget {
                                source_index: FIRST_FLOW_NODE_INDEX,
                                target_index: SECOND_FLOW_NODE_INDEX,
                            },
                        )
                        .await?;
                        seaglass_test_harness::test_setup::wait_for_selector_count_at_least(
                            &ctx.harness,
                            FLOW_EDGE_SELECTOR,
                            ONE_EDGE_COUNT,
                            seaglass_test_harness::wait_profiles::FLOW_EDGE_CREATE,
                        )
                        .await?;

                        let edge_count = ctx.harness.element_count(FLOW_EDGE_SELECTOR).await?;
                        assert!(
                            edge_count >= ONE_EDGE_COUNT,
                            "connection edge should render"
                        );
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::SHORT_NEGATIVE)
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_pipeline_connect_nodes"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_pipeline_delete_node() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_pipeline_delete_node",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("start from existing node to delete");
                        let initial_node_count = switch_to_populated_flow(&ctx.harness).await?;
                        let expected_node_count = count_after_delete(initial_node_count);

                        ctx.step("open node context menu");
                        let (node_x, node_y) = ctx
                            .harness
                            .element_center_by_first_matching(FLOW_NODE_SELECTOR)
                            .await?;
                        ctx.harness.open_context_menu_at(node_x, node_y).await?;
                        ctx.harness
                            .wait_for_test_id(
                                "context-menu-delete-node",
                                seaglass_test_harness::wait_profiles::FLOW_DELETE,
                            )
                            .await?;

                        ctx.step("delete node from context menu");
                        ctx.harness
                            .click_by_test_id("context-menu-delete-node")
                            .await?;
                        seaglass_test_harness::test_setup::wait_for_selector_count_at_most(
                            &ctx.harness,
                            FLOW_NODE_SELECTOR,
                            expected_node_count,
                            seaglass_test_harness::wait_profiles::FLOW_DELETE,
                        )
                        .await?;

                        let node_count = ctx.harness.element_count(FLOW_NODE_SELECTOR).await?;
                        assert_eq!(
                            node_count, expected_node_count,
                            "context menu delete should remove exactly one flow node"
                        );
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::SHORT_NEGATIVE)
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_pipeline_delete_node"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_pipeline_delete_without_selection_does_not_panic() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_pipeline_delete_without_selection_does_not_panic",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        // Empty reset is required: the sample flow may have a selected
                        // node, and deleting it would not exercise the no-selection path.
                        ctx.step("start from empty pipeline");
                        reset_to_empty_flow(&ctx.harness).await?;

                        ctx.step("run delete command with no selected node");
                        seaglass_test_harness::test_setup::open_command_palette(&ctx.harness)
                            .await?;
                        ctx.harness
                            .fill_input(COMMAND_PALETTE_INPUT_TEST_ID, DELETE_SELECTED_NODE_QUERY)
                            .await?;
                        ctx.harness
                            .wait_for_test_id(
                                DELETE_NODE_COMMAND_ITEM_TEST_ID,
                                seaglass_test_harness::wait_profiles::FLOW_DELETE,
                            )
                            .await?;
                        ctx.harness
                            .click_by_test_id(DELETE_NODE_COMMAND_ITEM_TEST_ID)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::SHORT_NEGATIVE)
                            .await?;

                        let node_count = ctx.harness.element_count(FLOW_NODE_SELECTOR).await?;
                        assert_eq!(
                            node_count, EMPTY_NODE_COUNT,
                            "no-op delete command should keep empty pipeline empty"
                        );
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::FLOW_DELETE)
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_pipeline_delete_without_selection_does_not_panic"
        );
    });
}
