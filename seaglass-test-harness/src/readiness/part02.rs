pub fn fail(label: impl Into<String>, detail: impl AsRef<str>) -> PreflightCheck {
    PreflightCheck {
        label: label.into(),
        status: PreflightCheckStatus::Fail,
        detail: sanitize_detail(detail.as_ref()),
    }
}

pub fn unknown(label: impl Into<String>, detail: impl AsRef<str>) -> PreflightCheck {
    PreflightCheck {
        label: label.into(),
        status: PreflightCheckStatus::Unknown,
        detail: sanitize_detail(detail.as_ref()),
    }
}

fn preflight_diagnostics(facts: &BrowserPreflightFacts) -> Vec<PreflightDiagnostic> {
    let mut diagnostics = checks(facts)
        .into_iter()
        .filter_map(check_diagnostic)
        .collect::<Vec<_>>();
    if viewport_invalid(&facts.viewport) {
        diagnostics.push(PreflightDiagnostic {
            class: PreflightFailureClass::ViewportInvalid,
            check: VIEWPORT_LABEL.to_owned(),
            detail: facts.viewport.detail.clone(),
        });
    }
    diagnostics
}

fn checks(facts: &BrowserPreflightFacts) -> Vec<PreflightCheck> {
    vec![
        facts.bridge_reachable.clone(),
        facts.app_ready.clone(),
        facts.rebuild_overlay_absent.clone(),
        facts.storage_isolation.clone(),
        facts.screenshot_capture.clone(),
        facts.console_capture.clone(),
        facts.artifact_root.clone(),
    ]
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "the matched enum is a closed internal protocol domain with positive and negative fixture coverage"))]
fn check_diagnostic(check: PreflightCheck) -> Option<PreflightDiagnostic> {
    match check.status {
        PreflightCheckStatus::Pass => None,
        PreflightCheckStatus::Fail => Some(PreflightDiagnostic {
            class: failure_class_for_label(&check.label),
            check: check.label,
            detail: check.detail,
        }),
        PreflightCheckStatus::Unknown => Some(PreflightDiagnostic {
            class: PreflightFailureClass::UnsupportedState,
            check: check.label,
            detail: check.detail,
        }),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
fn failure_class_for_label(label: &str) -> PreflightFailureClass {
    match label {
        "bridge_reachable" => PreflightFailureClass::BridgeUnreachable,
        APP_READY_LABEL => PreflightFailureClass::AppNotReady,
        REBUILD_OVERLAY_LABEL => PreflightFailureClass::AppBuildOverlay,
        STORAGE_LABEL => PreflightFailureClass::StorageUnavailable,
        SCREENSHOT_LABEL => PreflightFailureClass::ScreenshotUnavailable,
        CONSOLE_LABEL => PreflightFailureClass::ConsoleUnavailable,
        ARTIFACT_ROOT_LABEL => PreflightFailureClass::DownloadArtifactRootUnavailable,
        _ => PreflightFailureClass::UnsupportedState,
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
fn viewport_invalid(viewport: &ViewportFacts) -> bool {
    viewport.width.unwrap_or_default() == 0 || viewport.height.unwrap_or_default() == 0
}

fn has_rebuild_overlay_marker(page_text: &str) -> bool {
    page_text.contains(DX_REBUILD_OVERLAY_MARKER) || page_text.contains(DX_REBUILD_OVERLAY_TOAST)
}

fn sanitize_detail(detail: &str) -> String {
    let trimmed = detail.trim();
    if trimmed.is_empty() {
        return EMPTY_DETAIL.to_owned();
    }
    let lower = trimmed.to_ascii_lowercase();
    if SENSITIVE_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
    {
        return "detail redacted because it contained a sensitive marker".to_owned();
    }
    truncate_detail(trimmed)
}

fn truncate_detail(detail: &str) -> String {
    if detail.len() <= CHECK_DETAIL_LIMIT {
        return detail.to_owned();
    }
    let mut truncated = String::new();
    for character in detail.chars() {
        if truncated.len() >= CHECK_DETAIL_LIMIT {
            break;
        }
        truncated.push(character);
    }
    truncated
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
fn push_line(output: &mut String, label: &str, value: &str) {
    output.push_str("- ");
    output.push_str(label);
    output.push_str(": ");
    output.push_str(value);
    output.push('\n');
}

#[cfg(test)]
mod tests;
