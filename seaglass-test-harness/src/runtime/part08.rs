impl<D: crate::driver::BrowserDriver> WebTestHarness<D> {
    /// Wait until the app-level idle signal reports no pending Seaglass work.
    pub async fn wait_for_app_idle(&self, timeout: std::time::Duration) -> Result<(), HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let result = async {
            let start = seaglass_test_time::merge_instant();
            let mut last_state = None;

            loop {
                if last_state.is_some() && start.elapsed() >= timeout {
                    return Err(app_idle_timeout_error(timeout, last_state));
                }

                let state = self.app_idle_state().await?;
                if state.is_idle {
                    return Ok(());
                }
                last_state = Some(state);

                let remaining = timeout.saturating_sub(start.elapsed());
                let sleep_for = remaining.min(Self::POLL_INTERVAL);
                if sleep_for.is_zero() {
                    continue;
                }
                tokio::time::sleep(sleep_for).await;
            }
        }
        .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Wait,
            "wait_for_app_idle",
            None,
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    /// Read the structured app-state snapshot exposed by the Seaglass test hook.
    pub async fn app_state_snapshot(&self) -> Result<AppStateSnapshot, HarnessError> {
        let result = self
            .driver
            .exec_js(&self.tab, crate::dom_queries::app_state_snapshot_script())
            .await?;
        parse_app_state_response(&result)
    }

    /// Wait for a predicate over structured app-state snapshots.
    pub async fn wait_for_app_state<F>(
        &self,
        timeout: std::time::Duration,
        condition_label: &str,
        predicate: F,
    ) -> Result<AppStateSnapshot, HarnessError>
    where
        F: Fn(&AppStateSnapshot) -> bool,
    {
        let started = seaglass_test_time::merge_instant();
        let condition = condition_label.to_owned();
        let result = async {
            let start = seaglass_test_time::merge_instant();
            let mut last_state = None;

            loop {
                if last_state.is_some() && start.elapsed() >= timeout {
                    return Err(app_state_timeout_error(
                        timeout,
                        condition.clone(),
                        last_state,
                    ));
                }

                let state = self.app_state_snapshot().await?;
                if predicate(&state) {
                    return Ok(state);
                }
                last_state = Some(state);

                let remaining = timeout.saturating_sub(start.elapsed());
                let sleep_for = remaining.min(Self::POLL_INTERVAL);
                if sleep_for.is_zero() {
                    continue;
                }
                tokio::time::sleep(sleep_for).await;
            }
        }
        .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Wait,
            "wait_for_app_state",
            Some(condition_label.to_owned()),
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    /// Wait until the command palette open state matches the expected value.
    pub async fn wait_for_command_palette_open(
        &self,
        is_expected_open: bool,
        timeout: std::time::Duration,
    ) -> Result<AppStateSnapshot, HarnessError> {
        let condition = format!("command_palette_open={is_expected_open}");
        self.wait_for_app_state(timeout, &condition, |state| {
            state.command_palette_open == is_expected_open
        })
        .await
    }

    /// Wait until the flow edge count reaches at least the expected count.
    pub async fn wait_for_flow_edge_count_at_least(
        &self,
        minimum_edge_count: u64,
        timeout: std::time::Duration,
    ) -> Result<AppStateSnapshot, HarnessError> {
        let condition = format!("flow_edge_count>={minimum_edge_count}");
        self.wait_for_app_state(timeout, &condition, |state| {
            state.flow.available && state.flow.edge_count >= minimum_edge_count
        })
        .await
    }

    /// Wait until table facts are available and ready.
    pub async fn wait_for_table_ready(
        &self,
        timeout: std::time::Duration,
    ) -> Result<AppStateSnapshot, HarnessError> {
        self.wait_for_app_state(timeout, "table_ready", |state| {
            state.table.available && state.table.ready
        })
        .await
    }

    /// Wait until the app snapshot reports the expected node count.
    pub async fn wait_for_node_count(
        &self,
        expected_node_count: u64,
        timeout: std::time::Duration,
    ) -> Result<AppStateSnapshot, HarnessError> {
        let condition = format!("node_count={expected_node_count}");
        self.wait_for_app_state(timeout, &condition, |state| {
            state.node_count == expected_node_count
        })
        .await
    }

    /// Read the structured app-readiness snapshot exposed by the Seaglass test hook.
    pub async fn app_readiness_snapshot(&self) -> Result<AppReadinessSnapshot, HarnessError> {
        let result = self
            .driver
            .exec_js(&self.tab, crate::dom_queries::app_readiness_snapshot_script())
            .await?;
        parse_app_readiness_response(&result)
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "the matched enum is a closed internal protocol domain with positive and negative fixture coverage"))]
    /// Wait until a named app-readiness milestone reports `ready`.
    pub async fn wait_for_readiness_milestone(
        &self,
        milestone: AppReadinessMilestoneName,
        timeout: std::time::Duration,
    ) -> Result<AppReadinessSnapshot, HarnessError> {
        let started = seaglass_test_time::merge_instant();
        let result = async {
            let start = seaglass_test_time::merge_instant();
            let mut last_state = None;

            loop {
                if last_state.is_some() && start.elapsed() >= timeout {
                    return Err(app_readiness_timeout_error(timeout, milestone, last_state));
                }

                let snapshot = self.app_readiness_snapshot().await?;
                let observed = milestone.milestone(&snapshot);
                match observed.state {
                    AppReadinessStatus::Ready => return Ok(snapshot),
                    AppReadinessStatus::Error => {
                        return Err(app_readiness_error(milestone, snapshot));
                    }
                    AppReadinessStatus::Pending | AppReadinessStatus::Unavailable => {
                        last_state = Some(snapshot);
                    }
                }

                let remaining = timeout.saturating_sub(start.elapsed());
                let sleep_for = remaining.min(Self::POLL_INTERVAL);
                if sleep_for.is_zero() {
                    continue;
                }
                tokio::time::sleep(sleep_for).await;
            }
        }
        .await;
        self.emit_timing(
            crate::timing::TimingSpanKind::Wait,
            "wait_for_readiness_milestone",
            Some(milestone.label().to_owned()),
            timing_outcome_for_result(&result),
            started.elapsed(),
        );
        result
    }

    }
