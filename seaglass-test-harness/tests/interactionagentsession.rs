#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Agent-session browser verification for MCP/agent-controlled UI affordances.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_agent_session)' --run-ignored all

mod common;

use seaglass_test_harness::driver::BrowserDriver;

const AGENT_PANEL_TEST_ID: &str = "agent-panel";
const AGENT_PANEL_SELECTOR: &str = "[data-testid='agent-panel']";
const FLOW_NODE_SELECTOR: &str = "[data-testid^=\"flow-node-\"]";
const ONE_NODE_COUNT: u32 = 1;
const UI_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const SETTLE_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

struct AgentSessionDriver<'a> {
    harness: &'a seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
}

impl<'a> AgentSessionDriver<'a> {
    const fn new(
        harness: &'a seaglass_test_harness::harness::WebTestHarness<
            seaglass_test_harness::drivers::omp::OmpDriver,
        >,
    ) -> Self {
        Self { harness }
    }

    async fn dom_click_by_test_id(
        &self,
        test_id: &str,
    ) -> Result<(), seaglass_test_harness::harness::HarnessError> {
        let escaped = test_id.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            r#"(() => {{
                const el = document.querySelector('[data-testid="{escaped}"]');
                if (!el) return JSON.stringify({{found: false}});
                el.scrollIntoView({{block: 'center', inline: 'center'}});
                el.click();
                return JSON.stringify({{found: true}});
            }})()"#
        );
        let result = self
            .harness
            .driver()
            .exec_js(self.harness.tab(), &script)
            .await?;
        let parsed: serde_json::Value =
            serde_json::from_str(&result).unwrap_or(serde_json::Value::Null);
        if parsed.get("found").and_then(serde_json::Value::as_bool) == Some(true) {
            Ok(())
        } else {
            Err(
                seaglass_test_harness::harness::HarnessError::ElementNotFound {
                    selector: "[data-testid]".to_owned(),
                    text: test_id.to_owned(),
                },
            )
        }
    }

    async fn read_ready_panel_text(
        &self,
    ) -> Result<String, seaglass_test_harness::harness::HarnessError> {
        self.harness.scoped_text(AGENT_PANEL_SELECTOR).await
    }

    async fn request_preview(
        &self,
    ) -> Result<String, seaglass_test_harness::harness::HarnessError> {
        self.dom_click_by_test_id("agent-preview-button").await?;
        self.harness
            .wait_for_text_in_test_id(AGENT_PANEL_TEST_ID, "Preview requested", UI_WAIT)
            .await?;
        self.read_ready_panel_text().await
    }

    async fn set_read_only(&self) -> Result<(), seaglass_test_harness::harness::HarnessError> {
        self.dom_click_by_test_id("agent-trust-read-only").await?;
        self.harness
            .wait_for_text_in_test_id(AGENT_PANEL_TEST_ID, "read-only", UI_WAIT)
            .await
    }

    async fn add_node_through_viewmodel_shell(
        &self,
    ) -> Result<(), seaglass_test_harness::harness::HarnessError> {
        seaglass_test_harness::test_setup::click_menu_item(
            self.harness,
            seaglass_test_harness::test_setup::MenuItemTarget {
                menu_test_id: "pipeline-menu",
                item_test_id: "pipeline-add-node-button",
            },
        )
        .await
    }

    async fn select_first_node(&self) -> Result<(), seaglass_test_harness::harness::HarnessError> {
        let (x, y) = self
            .harness
            .element_center_by_first_matching(FLOW_NODE_SELECTOR)
            .await?;
        self.harness
            .driver()
            .click(self.harness.tab(), x, y)
            .await?;
        Ok(())
    }
}

async fn observe_current_agent_flow(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(AgentSessionDriver<'_>, u32), seaglass_test_harness::harness::HarnessError> {
    seaglass_test_harness::test_setup::switch_to_flow_view(harness).await?;
    seaglass_test_harness::test_setup::wait_for_selector_count_at_least(
        harness,
        FLOW_NODE_SELECTOR,
        ONE_NODE_COUNT,
        UI_WAIT,
    )
    .await?;
    harness
        .wait_for_test_id(AGENT_PANEL_TEST_ID, UI_WAIT)
        .await?;
    let node_count = harness.element_count(FLOW_NODE_SELECTOR).await?;
    Ok((AgentSessionDriver::new(harness), node_count))
}

fn count_after_add(node_count: u32) -> u32 {
    node_count.saturating_add(ONE_NODE_COUNT)
}

fn node_count_label(node_count: u32) -> String {
    format!("{node_count} nodes")
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_agent_session_observes_and_reflects_agent_flow() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_agent_session_observes_and_reflects_agent_flow",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("observe current agent-session panel");
                        let (agent, initial_node_count) =
                            observe_current_agent_flow(&ctx.harness).await?;
                        let initial = agent.read_ready_panel_text().await?;
                        let initial_label = node_count_label(initial_node_count);
                        assert!(
                            initial.contains(&initial_label),
                            "initial observation should report visible graph count {initial_label}: {initial}"
                        );

                        ctx.step("request an agent preview and verify audit state");
                        let preview_text = agent.request_preview().await?;
                        assert!(
                            preview_text.contains("Preview requested"),
                            "preview control should be reflected in audit log: {preview_text}"
                        );

                        ctx.step("add/select node through existing viewmodel-backed UI shell");
                        let expected_node_count = count_after_add(initial_node_count);
                        agent.add_node_through_viewmodel_shell().await?;
                        seaglass_test_harness::test_setup::wait_for_selector_count_at_least(
                            &ctx.harness,
                            FLOW_NODE_SELECTOR,
                            expected_node_count,
                            UI_WAIT,
                        )
                        .await?;
                        agent.select_first_node().await?;

                        ctx.step("verify agent observation panel tracks visible graph state");
                        let expected_label = node_count_label(expected_node_count);
                        ctx.harness
                            .wait_for_text_in_test_id(AGENT_PANEL_TEST_ID, &expected_label, UI_WAIT)
                            .await?;
                        let final_panel = agent.read_ready_panel_text().await?;
                        assert!(
                            final_panel.contains("Validation / Run"),
                            "agent panel should expose validation/run section: {final_panel}"
                        );
                        assert!(
                            final_panel.contains("artifact handles"),
                            "agent panel should report run artifact state: {final_panel}"
                        );
                        ctx.harness.wait_for_no_panic(SETTLE_WAIT).await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_agent_session_observes_and_reflects_agent_flow"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_agent_session_read_only_rejects_visible_mutation() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_agent_session_read_only_rejects_visible_mutation",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("start with visible graph state");
                        let (agent, initial_node_count) =
                            observe_current_agent_flow(&ctx.harness).await?;

                        ctx.step("switch agent policy to read-only");
                        agent.set_read_only().await?;
                        let is_apply_disabled = ctx
                            .harness
                            .element_attribute("agent-apply-button", "disabled")
                            .await?
                            .is_some();
                        assert!(
                            is_apply_disabled,
                            "read-only policy must disable agent apply"
                        );

                        ctx.step(
                            "attempt invalid/denied action and ensure visible graph is unchanged",
                        );
                        agent.dom_click_by_test_id("agent-preview-button").await?;
                        ctx.harness
                            .wait_for_text_in_test_id(
                                AGENT_PANEL_TEST_ID,
                                "Preview requested",
                                UI_WAIT,
                            )
                            .await?;
                        let node_count = ctx.harness.element_count(FLOW_NODE_SELECTOR).await?;
                        assert_eq!(
                            node_count, initial_node_count,
                            "denied/read-only agent controls must not mutate visible pipeline state"
                        );
                        ctx.harness.wait_for_no_panic(SETTLE_WAIT).await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_agent_session_read_only_rejects_visible_mutation"
        );
    });
}
