const BRIDGE_REACHABLE_LABEL: &str = "bridge_reachable";
const APP_READY_LABEL: &str = "app_ready";
const ARTIFACT_ROOT_LABEL: &str = "download_or_artifact_root";
const CONSOLE_LABEL: &str = "console_capture";
const DEFAULT_MOCK_APP_URL: &str = "http://localhost:8090";
const DEFAULT_MOCK_BRIDGE_URL: &str = "http://127.0.0.1:8234/v1";
const DEFAULT_READY_SELECTOR: &str = ".dock-tab";
const MOCK_VIEWPORT_HEIGHT: u32 = 768;
const MOCK_VIEWPORT_SCALE: &str = "1";
const MOCK_VIEWPORT_WIDTH: u32 = 1024;
const PREFLIGHT_PROBE_FILE: &str = ".seaglass-browser-preflight-probe";
const REBUILD_OVERLAY_LABEL: &str = "dioxus_rebuild_overlay_absent";
const SCREENSHOT_LABEL: &str = "screenshot_capture";
const STORAGE_LABEL: &str = "storage_isolation";
const USAGE: &str = "usage: browser-preflight-doctor [--mock healthy|bridge-unreachable|app-not-ready|overlay|storage-failure|screenshot-failure|console-failure|artifact-root-failure|unsafe-artifact-root] [--artifact-root PATH]";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Options {
    mock: Option<MockCase>,
    artifact_root: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MockCase {
    Healthy,
    BridgeUnreachable,
    AppNotReady,
    Overlay,
    StorageFailure,
    ScreenshotFailure,
    ConsoleFailure,
    ArtifactRootFailure,
    UnsafeArtifactRoot,
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("unknown argument: {0}\n{USAGE}")]
    UnknownArgument(String),
    #[error("missing value for {0}\n{USAGE}")]
    MissingValue(&'static str),
    #[error("unknown mock case: {0}\n{USAGE}")]
    UnknownMockCase(String),
    #[error("failed to load browser test config: {0}")]
    Config(String),
    #[error("failed to initialize OMP browser bridge driver: {0}")]
    DriverInit(String),
}

#[tokio::main]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambient_env, reason = "the CLI shell owns process arguments and passes explicit values into the preflight core"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::no_unwrap, reason = "the tokio main macro generates checked runtime initialization; the visible shell handles every application error as an exit code"))]
async fn main() -> std::process::ExitCode {
    match run(std::env::args().skip(1)).await {
        Ok(report) => {
            print!("{}", seaglass_test_harness::preflight::render_preflight_report(&report));
            exit_code_for_outcome(report.outcome)
        }
        Err(error) => {
            eprintln!("browser-preflight-doctor failed: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

async fn run(args: impl IntoIterator<Item = String>) -> Result<seaglass_test_harness::preflight::BrowserPreflightReport, Error> {
    let options = parse_args(args)?;
    if let Some(mock) = options.mock {
        return Ok(mock_report(mock));
    }
    live_report(options).await
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "the argument parser returns typed usage errors while positive and negative parser tests assert every branch"))]
fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Options, Error> {
    let args = args.into_iter().collect::<Vec<_>>();
    let mut options = Options {
        mock: None,
        artifact_root: None,
    };
    let mut index = 0_usize;
    while index < args.len() {
        match args[index].as_str() {
            "--mock" => {
                options.mock = Some(parse_mock_case(&next_value(&args, &mut index, "--mock")?)?);
            }
            "--artifact-root" => {
                options.artifact_root = Some(next_value(&args, &mut index, "--artifact-root")?);
            }
            "--help" | "-h" => return Err(Error::Usage),
            other => return Err(Error::UnknownArgument(other.to_owned())),
        }
        index = index.saturating_add(1);
    }
    Ok(options)
}

fn next_value(args: &[String], index: &mut usize, flag: &'static str) -> Result<String, Error> {
    *index = index.saturating_add(1);
    args.get(*index)
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .ok_or(Error::MissingValue(flag))
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because invalid mock values require an owned diagnostic string"))]
fn parse_mock_case(value: &str) -> Result<MockCase, Error> {
    match value {
        "healthy" => Ok(MockCase::Healthy),
        "bridge-unreachable" => Ok(MockCase::BridgeUnreachable),
        "app-not-ready" => Ok(MockCase::AppNotReady),
        "overlay" => Ok(MockCase::Overlay),
        "storage-failure" => Ok(MockCase::StorageFailure),
        "screenshot-failure" => Ok(MockCase::ScreenshotFailure),
        "console-failure" => Ok(MockCase::ConsoleFailure),
        "artifact-root-failure" => Ok(MockCase::ArtifactRootFailure),
        "unsafe-artifact-root" => Ok(MockCase::UnsafeArtifactRoot),
        other => Err(Error::UnknownMockCase(other.to_owned())),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "the pure report builder returns classified facts while positive and negative mock-case tests assert outcomes"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because report construction allocates owned diagnostic fields"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "MockCase is a closed CLI fixture domain and positive and negative parser tests cover its accepted variants"))]
fn mock_report(mock: MockCase) -> seaglass_test_harness::preflight::BrowserPreflightReport {
    let mut facts = seaglass_test_harness::preflight::BrowserPreflightFacts::healthy(
        DEFAULT_MOCK_BRIDGE_URL,
        DEFAULT_MOCK_APP_URL,
        DEFAULT_READY_SELECTOR,
        seaglass_test_harness::preflight::ViewportFacts::configured(
            MOCK_VIEWPORT_WIDTH,
            MOCK_VIEWPORT_HEIGHT,
            MOCK_VIEWPORT_SCALE,
        ),
    );
    match mock {
        MockCase::Healthy => {}
        MockCase::BridgeUnreachable => {
            facts = seaglass_test_harness::preflight::BrowserPreflightFacts::with_bridge_blocker(
                DEFAULT_MOCK_BRIDGE_URL,
                DEFAULT_MOCK_APP_URL,
                DEFAULT_READY_SELECTOR,
                "connection refused",
            );
        }
        MockCase::AppNotReady => facts.app_ready = seaglass_test_harness::preflight::fail(APP_READY_LABEL, "ready selector missing"),
        MockCase::Overlay => {
            facts.rebuild_overlay_absent = seaglass_test_harness::preflight::overlay_absence_check("Your app is being rebuilt");
        }
        MockCase::StorageFailure => facts.storage_isolation = seaglass_test_harness::preflight::fail(STORAGE_LABEL, "storage_error"),
        MockCase::ScreenshotFailure => {
            facts.screenshot_capture = seaglass_test_harness::preflight::fail(SCREENSHOT_LABEL, "screenshot endpoint failed");
        }
        MockCase::ConsoleFailure => {
            facts.console_capture = seaglass_test_harness::preflight::fail(CONSOLE_LABEL, "console endpoint failed");
        }
        MockCase::ArtifactRootFailure | MockCase::UnsafeArtifactRoot => {
            facts.artifact_root = seaglass_test_harness::preflight::fail(ARTIFACT_ROOT_LABEL, "artifact root unavailable");
        }
    }
    seaglass_test_harness::preflight::classify_preflight(facts)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "the imperative preflight shell returns a complete structured report and preserves each adapter failure as report evidence"))]
async fn live_report(options: Options) -> Result<seaglass_test_harness::preflight::BrowserPreflightReport, Error> {
    let config = seaglass_test_harness::config::load_test_config_auto().map_err(|error| Error::Config(error.to_string()))?;
    let artifact_root = options
        .artifact_root
        .clone()
        .unwrap_or_else(|| config.captures_dir.clone());
    let driver =
        seaglass_test_harness::drivers::omp::OmpDriver::new(&config.driver_url).map_err(|error| Error::DriverInit(error.to_string()))?;
    if let Err(error) = driver.health_check().await {
        return Ok(seaglass_test_harness::preflight::classify_preflight(seaglass_test_harness::preflight::BrowserPreflightFacts::with_bridge_blocker(
            &config.driver_url,
            &config.app_url,
            &config.ready_selector,
            error.to_string(),
        )));
    }

    let harness = match seaglass_test_harness::harness::WebTestHarness::new(driver, config.clone()).await {
        Ok(harness) => harness,
        Err(error) => return Ok(report_for_app_setup_failure(&config, error)),
    };
    let report = live_report_with_harness(&harness, &config, &artifact_root).await;
    if let Err(error) = harness.teardown().await {
        eprintln!("browser-preflight-doctor teardown warning: {error}");
    }
    Ok(report)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "the imperative preflight shell collects independent capability checks into a structured report without panicking"))]
async fn live_report_with_harness(
    harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>,
    config: &seaglass_test_harness::config::TestConfig,
    artifact_root: &str,
) -> seaglass_test_harness::preflight::BrowserPreflightReport {
    let page_text = harness
        .page_text()
        .await
        .unwrap_or_else(|error| error.to_string());
    let rebuild_overlay_absent = seaglass_test_harness::preflight::overlay_absence_check(&page_text);
    let app_ready = check_result(
        harness.wait_for_ready().await,
        CheckResultContext {
            label: APP_READY_LABEL,
            success_detail: "ready selector is present",
        },
    );
    let storage_isolation = check_result(
        harness.probe_storage_capability().await,
        CheckResultContext {
            label: STORAGE_LABEL,
            success_detail: "namespaced storage probe succeeded",
        },
    );
    let screenshot_capture = check_result(
        harness
            .capture_screenshot("browser_preflight_doctor")
            .await
            .map(|_| ()),
        CheckResultContext {
            label: SCREENSHOT_LABEL,
            success_detail: "screenshot capture succeeded",
        },
    );
    let console_capture = check_result(
        harness.console_logs().await.map(|_| ()),
        CheckResultContext {
            label: CONSOLE_LABEL,
            success_detail: "console capture succeeded",
        },
    );
    let artifact_root = artifact_root_check(artifact_root);
    let viewport = viewport_facts(harness.viewport_snapshot().await);
    seaglass_test_harness::preflight::classify_preflight(seaglass_test_harness::preflight::BrowserPreflightFacts {
        bridge_url: config.driver_url.clone(),
        app_url: config.app_url.clone(),
        ready_selector: config.ready_selector.clone(),
        bridge_reachable: seaglass_test_harness::preflight::pass(BRIDGE_REACHABLE_LABEL, "OMP browser bridge /tabs endpoint responded"),
        app_ready,
        rebuild_overlay_absent,
        storage_isolation,
        screenshot_capture,
        console_capture,
        artifact_root,
        viewport,
    })
}

fn report_for_app_setup_failure(
    config: &seaglass_test_harness::config::TestConfig,
    error: seaglass_test_harness::harness::HarnessError,
) -> seaglass_test_harness::preflight::BrowserPreflightReport {
    seaglass_test_harness::preflight::classify_preflight(seaglass_test_harness::preflight::BrowserPreflightFacts {
        bridge_url: config.driver_url.clone(),
        app_url: config.app_url.clone(),
        ready_selector: config.ready_selector.clone(),
        bridge_reachable: seaglass_test_harness::preflight::pass(BRIDGE_REACHABLE_LABEL, "OMP browser bridge /tabs endpoint responded"),
        app_ready: seaglass_test_harness::preflight::fail(APP_READY_LABEL, error.to_string()),
        rebuild_overlay_absent: seaglass_test_harness::preflight::pass(
            REBUILD_OVERLAY_LABEL,
            "not observed before app setup failure",
        ),
        storage_isolation: seaglass_test_harness::preflight::fail(STORAGE_LABEL, "skipped after app setup failure"),
        screenshot_capture: seaglass_test_harness::preflight::fail(SCREENSHOT_LABEL, "skipped after app setup failure"),
        console_capture: seaglass_test_harness::preflight::fail(CONSOLE_LABEL, "skipped after app setup failure"),
        artifact_root: seaglass_test_harness::preflight::fail(ARTIFACT_ROOT_LABEL, "skipped after app setup failure"),
        viewport: seaglass_test_harness::preflight::ViewportFacts::unknown("skipped after app setup failure"),
    })
}
