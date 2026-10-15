use crate::interface::BrowserDriver;











/// Generic shared session — boots once, shared across tests.
///
/// Generic over the driver — use `SharedSession` (OMP browser) for E2E tests,
/// `MockSharedSession` for unit tests.
pub struct SharedSessionInner<D: crate::driver::BrowserDriver> {
    driver: D,
    tab: crate::driver::TabId,
    config: crate::config::TestConfig,
    boot_duration: Option<std::time::Duration>,
}

/// Concrete OMP browser session for E2E tests.
pub type SharedSession = SharedSessionInner<crate::drivers::omp::OmpDriver>;

/// Mock session for unit testing smoke-style patterns.
pub type MockSharedSession = SharedSessionInner<crate::drivers::mock::MockDriver>;

/// Global singleton — initialized once per test binary.
static SESSION: tokio::sync::OnceCell<SharedSession> = tokio::sync::OnceCell::const_new();

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
fn duration_millis_u64(duration: std::time::Duration) -> u64 {
    match u64::try_from(duration.as_millis()) {
        Ok(milliseconds) => milliseconds,
        Err(_) => u64::MAX,
    }
}

fn config_error(error: impl std::fmt::Display) -> crate::harness::HarnessError {
    crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(format!(
        "failed to load test config: {error}"
    )))
}

impl SharedSession {
    /// Get or initialize the shared session.
    ///
    /// First call: creates an OMP bridge driver, health-checks, opens a tab, and waits
    /// for WASM to become ready.
    ///
    /// Subsequent calls: returns the cached session immediately.
    pub async fn get() -> Result<&'static SharedSession, crate::harness::HarnessError> {
        SESSION
            .get_or_try_init(|| async {
                let config = crate::config::load_test_config_auto().map_err(config_error)?;
                let driver = crate::drivers::omp::OmpDriver::new(&config.driver_url).map_err(crate::harness::HarnessError::Driver)?;
                driver.health_check().await.map_err(crate::harness::HarnessError::Driver)?;

                let tab = driver
                    .create_tab(&config.app_url)
                    .await
                    .map_err(crate::harness::HarnessError::Driver)?;

                // Poll for readiness using the same 250ms cadence as WebTestHarness
                let script = crate::dom_queries::selector_exists_script(&config.ready_selector);
                let ready_wait = config.wasm_init_timeout();
                let start = seaglass_test_time::merge_instant();
                let is_ready =
                    crate::polling::poll_until(ready_wait, crate::polling::DEFAULT_POLL_INTERVAL, || {
                        let driver = &driver;
                        let tab = &tab;
                        let script = script.clone();
                        async move {
                            driver
                                .exec_js(tab, &script)
                                .await
                                .map(|result| result == "true")
                                .unwrap_or(false)
                        }
                    })
                    .await;
                if !is_ready {
                    return Err(crate::harness::HarnessError::Timeout(ready_wait));
                }
                normalize_shared_data_table_view(&driver, &tab, ready_wait).await?;

                let boot_elapsed = start.elapsed();
                tracing::info!(
                    boot_ms = duration_millis_u64(boot_elapsed),
                    "SharedSession ready"
                );

                Ok(SharedSessionInner {
                    driver,
                    tab,
                    config,
                    boot_duration: Some(boot_elapsed),
                })
            })
            .await
    }
}

async fn normalize_shared_data_table_view<D: crate::driver::BrowserDriver>(
    driver: &D,
    tab: &crate::driver::TabId,
    timeout: std::time::Duration,
) -> Result<(), crate::harness::HarnessError> {
    let result = driver
        .exec_js(tab, &crate::dom_queries::data_table_view_activation_script())
        .await
        .map_err(crate::harness::HarnessError::Driver)?;
    if result == crate::dom_queries::DATA_TABLE_VIEW_ACTIVATION_CLICKED {
        wait_for_shared_data_table_visible(driver, tab, timeout).await?;
    }
    Ok(())
}

async fn wait_for_shared_data_table_visible<D: crate::driver::BrowserDriver>(
    driver: &D,
    tab: &crate::driver::TabId,
    timeout: std::time::Duration,
) -> Result<(), crate::harness::HarnessError> {
    let script = crate::dom_queries::data_table_visible_script();
    let is_visible = crate::polling::poll_until(timeout, crate::polling::DEFAULT_POLL_INTERVAL, || {
        let script = script.clone();
        async move {
            driver
                .exec_js(tab, &script)
                .await
                .map(|result| result == "true")
                .unwrap_or(false)
        }
    })
    .await;
    if is_visible {
        Ok(())
    } else {
        Err(crate::harness::HarnessError::Timeout(timeout))
    }
}

impl MockSharedSession {
    /// Create a mock shared session for unit tests.
    /// No OnceCell — each test creates its own.
    pub async fn new(driver: crate::drivers::mock::MockDriver, config: crate::config::TestConfig) -> Result<Self, crate::harness::HarnessError> {
        let tab = driver
            .create_tab(&config.app_url)
            .await
            .map_err(crate::harness::HarnessError::Driver)?;
        Ok(Self {
            driver,
            tab,
            config,
            boot_duration: None,
        })
    }
}
