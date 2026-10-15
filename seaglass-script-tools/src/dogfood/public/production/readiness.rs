use super::*;

pub(super) fn validate(inputs: &super::loaded::ViewInputs<'_>) -> Result<()> {
    debug_assert!(!inputs.release_connector_scope.is_empty());
    debug_assert!(inputs.checklist.is_object());

    connector_scope::validate(inputs.release_connector_scope)?;
    plan(&format!(
        "{}\n{}",
        inputs.readiness_plan_doc, inputs.readiness_plan_nickel
    ))?;
    canonical_source(CanonicalSources {
        nickel: inputs.readiness_plan_nickel,
        markdown: inputs.readiness_plan_doc,
        checklist: inputs.checklist,
    })?;

    for (text, name) in [
        (inputs.readiness, "release readiness docs"),
        (inputs.support, "support matrix"),
        (
            inputs.release_connector_scope,
            "release connector support scope docs",
        ),
        (inputs.release_contract, "release rail"),
        (
            inputs.readiness_plan_doc,
            "public-production readiness plan docs",
        ),
        (inputs.checklist_doc, "public-production checklist docs"),
    ] {
        validate_text(NamedText { text, name })?;
    }

    if !inputs
        .release_contract
        .contains("internal dogfood readiness only; not public production readiness")
    {
        return Err(Error::ReleaseRailScope);
    }

    let combined_docs = format!(
        "{}\n{}\n{}",
        inputs.support, inputs.checklist_doc, inputs.readiness
    );
    for gate in NON_PROMOTING_GATES {
        if !combined_docs.contains(gate) {
            return Err(Error::MissingNonPromotionContext { gate });
        }
    }

    let readiness_surface_docs = format!(
        "{}\n{}\n{}",
        inputs.readiness, inputs.support, inputs.checklist_doc
    );
    for reference in REQUIRED_DOC_REFERENCES {
        if !readiness_surface_docs.contains(reference) {
            return Err(Error::MissingRequiredReference { reference });
        }
    }
    Ok(())
}

pub(super) fn plan(text: &str) -> Result<()> {
    debug_assert!(text.is_char_boundary(text.len()));
    debug_assert!(!REQUIRED_READINESS_PLAN_MARKERS.is_empty());

    let lowered = text.to_lowercase();
    for marker in REQUIRED_READINESS_PLAN_MARKERS {
        require_marker(MarkerNeedle {
            lowered: &lowered,
            marker,
        })?;
    }
    for family_id in REQUIRED_EVIDENCE_FAMILY_IDS {
        require_marker(MarkerNeedle {
            lowered: &lowered,
            marker: family_id,
        })?;
    }
    for artifact in [
        "evidence/public-production/release-criteria/release-criteria.md",
        "evidence/public-production/release-criteria/evidence.json",
        "evidence/public-production/customer-support-handoff/customer-support-handoff.md",
        "evidence/public-production/customer-support-handoff/evidence.json",
    ] {
        require_marker(MarkerNeedle {
            lowered: &lowered,
            marker: artifact,
        })?;
    }
    for marker in FORBIDDEN_READINESS_PLAN_MARKERS {
        if lowered.contains(marker) {
            return Err(Error::ForbiddenReadinessPlanMarker { marker });
        }
    }
    Ok(())
}

struct MarkerNeedle<'a> {
    lowered: &'a str,
    marker: &'static str,
}

fn require_marker(needle: MarkerNeedle<'_>) -> Result<()> {
    if !needle.lowered.contains(needle.marker) {
        return Err(Error::MissingReadinessPlanMarker {
            marker: needle.marker,
        });
    }
    Ok(())
}

pub(super) struct CanonicalSources<'a> {
    pub(super) nickel: &'a str,
    pub(super) markdown: &'a str,
    pub(super) checklist: &'a serde_json::Value,
}

struct CanonicalMarker<'a> {
    lowered: &'a str,
    marker: &'static str,
    surface: &'static str,
}

pub(super) fn canonical_source(sources: CanonicalSources<'_>) -> Result<()> {
    debug_assert!(sources.nickel.is_char_boundary(sources.nickel.len()));
    debug_assert!(sources.markdown.is_char_boundary(sources.markdown.len()));

    let nickel_lowered = sources.nickel.to_lowercase();
    let markdown_lowered = sources.markdown.to_lowercase();
    let checklist_lowered = sources.checklist.to_string().to_lowercase();

    for marker in REQUIRED_CANONICAL_READINESS_NICKEL_MARKERS {
        require_canonical_marker(CanonicalMarker {
            lowered: &nickel_lowered,
            marker,
            surface: "nickel",
        })?;
    }
    require_canonical_marker(CanonicalMarker {
        lowered: &markdown_lowered,
        marker: "public-production-readiness-plan.ncl",
        surface: "markdown",
    })?;
    for family_id in REQUIRED_EVIDENCE_FAMILY_IDS {
        require_canonical_marker(CanonicalMarker {
            lowered: &nickel_lowered,
            marker: family_id,
            surface: "nickel",
        })?;
        require_canonical_marker(CanonicalMarker {
            lowered: &markdown_lowered,
            marker: family_id,
            surface: "markdown",
        })?;
        require_canonical_marker(CanonicalMarker {
            lowered: &checklist_lowered,
            marker: family_id,
            surface: "readiness-json",
        })?;
    }
    for artifact in REQUIRED_PROFILE_BLOCKER_ARTIFACTS {
        if artifact.starts_with("evidence/public-production/") {
            require_canonical_marker(CanonicalMarker {
                lowered: &nickel_lowered,
                marker: artifact,
                surface: "nickel",
            })?;
            require_canonical_marker(CanonicalMarker {
                lowered: &markdown_lowered,
                marker: artifact,
                surface: "markdown",
            })?;
            require_canonical_marker(CanonicalMarker {
                lowered: &checklist_lowered,
                marker: artifact,
                surface: "readiness-json",
            })?;
        }
    }
    Ok(())
}

fn require_canonical_marker(needle: CanonicalMarker<'_>) -> Result<()> {
    if !needle.lowered.contains(&needle.marker.to_lowercase()) {
        return Err(Error::ReadinessPlanParityMismatch {
            marker: needle.marker,
            surface: needle.surface,
        });
    }
    Ok(())
}

pub(super) fn release_scope(text: &str) -> Result<()> {
    let lowered = text.to_lowercase();
    for marker in REQUIRED_CONNECTOR_SCOPE_MARKERS {
        if !lowered.contains(marker) {
            return Err(Error::MissingReleaseConnectorScopeMarker { marker });
        }
    }
    for marker in FORBIDDEN_CONNECTOR_SCOPE_MARKERS {
        if lowered.contains(marker) {
            return Err(Error::ForbiddenReleaseConnectorScopeMarker { marker });
        }
    }
    Ok(())
}

struct NamedText<'a> {
    text: &'a str,
    name: &'static str,
}

fn validate_text(input: NamedText<'_>) -> Result<()> {
    let lowered = input.text.to_lowercase();
    if !lowered.contains("public production") {
        return Err(Error::MissingPublicProductionText { name: input.name });
    }
    if !lowered.contains("not public production readiness")
        && !lowered.contains("unsupported-fail-closed")
        && !lowered.contains("not public production release")
    {
        return Err(Error::MissingFailClosedText { name: input.name });
    }

    Ok(())
}
