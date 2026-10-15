const APP_READY_LABEL: &str = "app_ready";
const ARTIFACT_ROOT_LABEL: &str = "download_or_artifact_root";
const BOUNDARY_TEXT: &str = "preflight proves only local browser rail prerequisites; it is not browser workflow, visual, broad browser/device, dogfood, VM/browser, or public-production evidence";
const CHECK_DETAIL_LIMIT: usize = 240;
const CONSOLE_LABEL: &str = "console_capture";
const DX_REBUILD_OVERLAY_MARKER: &str = "Your app is being rebuilt";
const DX_REBUILD_OVERLAY_TOAST: &str = "__dx-toast";
const EMPTY_DETAIL: &str = "none";
const REBUILD_OVERLAY_LABEL: &str = "dioxus_rebuild_overlay_absent";
const SCREENSHOT_LABEL: &str = "screenshot_capture";
const STORAGE_LABEL: &str = "storage_isolation";
const VIEWPORT_LABEL: &str = "viewport";

const SENSITIVE_MARKERS: &[&str] = &[
    "authorization",
    "cookie",
    "credential",
    "password",
    "secret",
    "token",
];

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BrowserPreflightFacts {
    pub bridge_url: String,
    pub app_url: String,
    pub ready_selector: String,
    pub bridge_reachable: PreflightCheck,
    pub app_ready: PreflightCheck,
    pub rebuild_overlay_absent: PreflightCheck,
    pub storage_isolation: PreflightCheck,
    pub screenshot_capture: PreflightCheck,
    pub console_capture: PreflightCheck,
    pub artifact_root: PreflightCheck,
    pub viewport: ViewportFacts,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PreflightCheck {
    pub label: String,
    pub status: PreflightCheckStatus,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreflightCheckStatus {
    Pass,
    Fail,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ViewportFacts {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub device_scale_factor: Option<String>,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BrowserPreflightReport {
    pub outcome: PreflightOutcome,
    pub boundary: String,
    pub facts: BrowserPreflightFacts,
    pub diagnostics: Vec<PreflightDiagnostic>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreflightOutcome {
    Ready,
    Blocked,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PreflightDiagnostic {
    pub class: PreflightFailureClass,
    pub check: String,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreflightFailureClass {
    BridgeUnreachable,
    AppNotReady,
    AppBuildOverlay,
    StorageUnavailable,
    ScreenshotUnavailable,
    ConsoleUnavailable,
    DownloadArtifactRootUnavailable,
    ViewportInvalid,
    UnsupportedState,
}

impl BrowserPreflightFacts {
    pub fn healthy(
        bridge_url: impl Into<String>,
        app_url: impl Into<String>,
        ready_selector: impl Into<String>,
        viewport: ViewportFacts,
    ) -> Self {
        Self {
            bridge_url: bridge_url.into(),
            app_url: app_url.into(),
            ready_selector: ready_selector.into(),
            bridge_reachable: pass("bridge_reachable", "OMP browser bridge /tabs endpoint responded"),
            app_ready: pass(APP_READY_LABEL, "ready selector is present"),
            rebuild_overlay_absent: pass(REBUILD_OVERLAY_LABEL, "no visible rebuild overlay"),
            storage_isolation: pass(STORAGE_LABEL, "namespaced storage probe succeeded"),
            screenshot_capture: pass(SCREENSHOT_LABEL, "screenshot capture succeeded"),
            console_capture: pass(CONSOLE_LABEL, "console capture succeeded"),
            artifact_root: pass(ARTIFACT_ROOT_LABEL, "artifact root is writable"),
            viewport,
        }
    }

    pub fn with_bridge_blocker(
        bridge_url: impl Into<String>,
        app_url: impl Into<String>,
        ready_selector: impl Into<String>,
        detail: impl AsRef<str>,
    ) -> Self {
        let skipped = unknown(
            "skipped_after_bridge_failure",
            "skipped because the OMP browser bridge was unreachable",
        );
        Self {
            bridge_url: bridge_url.into(),
            app_url: app_url.into(),
            ready_selector: ready_selector.into(),
            bridge_reachable: fail("bridge_reachable", detail),
            app_ready: PreflightCheck {
                label: APP_READY_LABEL.to_owned(),
                ..skipped.clone()
            },
            rebuild_overlay_absent: PreflightCheck {
                label: REBUILD_OVERLAY_LABEL.to_owned(),
                ..skipped.clone()
            },
            storage_isolation: PreflightCheck {
                label: STORAGE_LABEL.to_owned(),
                ..skipped.clone()
            },
            screenshot_capture: PreflightCheck {
                label: SCREENSHOT_LABEL.to_owned(),
                ..skipped.clone()
            },
            console_capture: PreflightCheck {
                label: CONSOLE_LABEL.to_owned(),
                ..skipped.clone()
            },
            artifact_root: PreflightCheck {
                label: ARTIFACT_ROOT_LABEL.to_owned(),
                ..skipped
            },
            viewport: ViewportFacts::unknown("skipped because the OMP browser bridge was unreachable"),
        }
    }
}

impl ViewportFacts {
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    pub fn configured(width: u32, height: u32, device_scale_factor: impl Into<String>) -> Self {
        Self {
            width: Some(width),
            height: Some(height),
            device_scale_factor: Some(device_scale_factor.into()),
            detail: "viewport dimensions observed".to_owned(),
        }
    }

    pub fn unknown(detail: impl AsRef<str>) -> Self {
        Self {
            width: None,
            height: None,
            device_scale_factor: None,
            detail: sanitize_detail(detail.as_ref()),
        }
    }
}

pub fn classify_preflight(facts: BrowserPreflightFacts) -> BrowserPreflightReport {
    let diagnostics = preflight_diagnostics(&facts);
    let outcome = if diagnostics.is_empty() {
        PreflightOutcome::Ready
    } else {
        PreflightOutcome::Blocked
    };
    BrowserPreflightReport {
        outcome,
        boundary: BOUNDARY_TEXT.to_owned(),
        facts,
        diagnostics,
    }
}

pub fn overlay_absence_check(page_text: &str) -> PreflightCheck {
    if has_rebuild_overlay_marker(page_text) {
        return fail(
            REBUILD_OVERLAY_LABEL,
            "Dioxus rebuild overlay marker is visible; rebuild or restart the app",
        );
    }
    pass(REBUILD_OVERLAY_LABEL, "no visible rebuild overlay")
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
pub fn render_preflight_report(report: &BrowserPreflightReport) -> String {
    let mut output = String::new();
    output.push_str("# Browser preflight doctor\n\n");
    output.push_str(&format!("Outcome: {:?}\n", report.outcome));
    output.push_str(&format!("Boundary: {}\n\n", report.boundary));
    output.push_str("## Environment\n\n");
    push_line(&mut output, "OMP bridge URL", &report.facts.bridge_url);
    push_line(&mut output, "App URL", &report.facts.app_url);
    push_line(&mut output, "Ready selector", &report.facts.ready_selector);
    push_line(
        &mut output,
        "Viewport",
        &format!(
            "width={:?}, height={:?}, scale={:?}, detail={}",
            report.facts.viewport.width,
            report.facts.viewport.height,
            report.facts.viewport.device_scale_factor,
            report.facts.viewport.detail
        ),
    );
    output.push_str("\n## Checks\n\n");
    for check in checks(&report.facts) {
        push_line(
            &mut output,
            &check.label,
            &format!("{:?}: {}", check.status, check.detail),
        );
    }
    output.push_str("\n## Diagnostics\n\n");
    if report.diagnostics.is_empty() {
        output.push_str("- none\n");
    } else {
        for diagnostic in &report.diagnostics {
            output.push_str(&format!(
                "- {:?} at {}: {}\n",
                diagnostic.class, diagnostic.check, diagnostic.detail
            ));
        }
    }
    output
}

pub fn pass(label: impl Into<String>, detail: impl AsRef<str>) -> PreflightCheck {
    PreflightCheck {
        label: label.into(),
        status: PreflightCheckStatus::Pass,
        detail: sanitize_detail(detail.as_ref()),
    }
}
