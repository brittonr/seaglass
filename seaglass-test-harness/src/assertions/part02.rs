#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "the matched enum is a closed internal protocol domain with positive and negative fixture coverage"))]
/// Validate that visual metadata is complete enough for review.
pub fn validate_visual_metadata(
    metadata: &VisualComparisonMetadata<'_>,
) -> Result<(), Vec<VisualMetadataDiagnostic>> {
    let mut diagnostics = Vec::new();

    require_visual_field(metadata.target_name, "target_name", &mut diagnostics);
    require_visual_field(metadata.source_test, "source_test", &mut diagnostics);
    require_visual_field(
        metadata.viewport_config,
        "viewport_config",
        &mut diagnostics,
    );
    require_visual_field(
        metadata.artifacts.baseline_path,
        "baseline_path",
        &mut diagnostics,
    );
    require_visual_field(
        metadata.artifacts.capture_path,
        "capture_path",
        &mut diagnostics,
    );
    if metadata.artifacts.diff_path.trim().is_empty() {
        diagnostics.push(VisualMetadataDiagnostic::MissingDiffArtifact);
    }
    if metadata.pixel_threshold > MAX_REVIEWABLE_PIXEL_THRESHOLD {
        diagnostics.push(VisualMetadataDiagnostic::InvalidThreshold {
            threshold: metadata.pixel_threshold,
        });
    }
    match metadata.capture_kind {
        VisualCaptureKind::WholePage { rationale } => {
            if rationale.trim().is_empty() {
                diagnostics.push(VisualMetadataDiagnostic::MissingWholePageRationale);
            }
        }
        VisualCaptureKind::Region { test_id, rect } => {
            require_visual_field(test_id, "region_test_id", &mut diagnostics);
            if rect.width == 0 || rect.height == 0 {
                diagnostics.push(VisualMetadataDiagnostic::EmptyRegion);
            }
        }
    }

    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(diagnostics)
    }
}

/// Render visual metadata diagnostics for shell error messages.
pub fn render_visual_metadata_diagnostics(diagnostics: &[VisualMetadataDiagnostic]) -> String {
    diagnostics
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
/// Render a Markdown report for a visual mismatch and its artifacts.
pub fn render_visual_diff_report(
    report: &VisualDiffReport<'_>,
) -> Result<String, Vec<VisualMetadataDiagnostic>> {
    validate_visual_metadata(&report.metadata)?;

    let mut output = String::new();
    output.push_str("# Visual diff report\n\n");
    output.push_str("| Field | Value |\n");
    output.push_str("| --- | --- |\n");
    output.push_str(&format!("| Target | `{}` |\n", report.metadata.target_name));
    output.push_str(&format!(
        "| Source test | `{}` |\n",
        report.metadata.source_test
    ));
    output.push_str(&format!(
        "| Capture scope | {} |\n",
        visual_capture_kind_summary(report.metadata.capture_kind)
    ));
    output.push_str(&format!(
        "| Viewport/config | {} |\n",
        report.metadata.viewport_config
    ));
    output.push_str(&format!(
        "| Pixel threshold | {} |\n",
        report.metadata.pixel_threshold
    ));
    output.push_str(&format!(
        "| Differing pixels | {} of {} |\n",
        report.differing_pixels, report.total_pixels
    ));
    output.push_str(&format!(
        "| Baseline | `{}` |\n",
        report.metadata.artifacts.baseline_path
    ));
    output.push_str(&format!(
        "| Capture | `{}` |\n",
        report.metadata.artifacts.capture_path
    ));
    output.push_str(&format!(
        "| Diff | `{}` |\n",
        report.metadata.artifacts.diff_path
    ));
    Ok(output)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
fn require_visual_field(
    value: &str,
    field: &'static str,
    diagnostics: &mut Vec<VisualMetadataDiagnostic>,
) {
    if value.trim().is_empty() {
        diagnostics.push(VisualMetadataDiagnostic::MissingField { field });
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "the matched enum is a closed internal protocol domain with positive and negative fixture coverage"))]
fn visual_capture_kind_summary(kind: VisualCaptureKind<'_>) -> String {
    match kind {
        VisualCaptureKind::WholePage { rationale } => format!("whole-page; rationale: {rationale}"),
        VisualCaptureKind::Region { test_id, rect } => format!(
            "region `data-testid={test_id}` at ({}, {}) {}x{}",
            rect.x, rect.y, rect.width, rect.height
        ),
    }
}

#[cfg(test)]
mod tests;
