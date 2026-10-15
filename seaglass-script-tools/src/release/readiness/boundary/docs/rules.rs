use super::*;

pub(super) fn source(source: &Source) -> Result<()> {
    if source.support_status != BOUNDED_SUPPORT_STATUS {
        return Err(Error::SourceField {
            field: "support_status",
        });
    }
    public_production(&source.public_production_boundary)?;
    required_connectors(&source.connectors)?;
    non_substitution_inputs(&source.public_production_boundary.non_substitution_inputs)?;
    operator_summary_handoff(&source.operator_summary_handoff)?;
    verification_rails(&source.verification_rails)?;
    no_forbidden_markers(DocText {
        path: SOURCE_PATH,
        text: &rendered_source_text(source),
    })?;
    Ok(())
}

fn public_production(boundary: &PublicProduction) -> Result<()> {
    debug_assert!(!UNSUPPORTED_FAIL_CLOSED.is_empty());
    debug_assert!(!GATE_NULL_MARKER.is_empty());

    if boundary.status != UNSUPPORTED_FAIL_CLOSED {
        return Err(Error::SourceField {
            field: "public_production_boundary.status",
        });
    }
    if boundary.required_by_default {
        return Err(Error::SourceField {
            field: "public_production_boundary.required_by_default",
        });
    }
    if boundary.gate != GATE_NULL_MARKER {
        return Err(Error::SourceField {
            field: "public_production_boundary.gate",
        });
    }
    if !boundary
        .required_completion_rule
        .contains("separate reviewed promotion")
    {
        return Err(Error::SourceField {
            field: "public_production_boundary.required_completion_rule",
        });
    }
    if boundary.evidence_replacements.is_empty() {
        return Err(Error::SourceField {
            field: "public_production_boundary.evidence_replacements",
        });
    }
    Ok(())
}

fn required_connectors(connectors: &[ConnectorSupportSlice]) -> Result<()> {
    debug_assert!(!REQUIRED_CONNECTOR_IDS.is_empty());
    debug_assert!(REQUIRED_CONNECTOR_IDS.iter().all(|id| !id.is_empty()));

    for required_id in REQUIRED_CONNECTOR_IDS {
        let connector = connectors
            .iter()
            .find(|connector| connector.id == *required_id);
        let Some(connector) = connector else {
            return Err(Error::SourceField {
                field: "connectors",
            });
        };
        if connector
            .unsupported_adjacent_capabilities
            .trim()
            .is_empty()
        {
            return Err(Error::SourceField {
                field: "connectors.unsupported_adjacent_capabilities",
            });
        }
        if connector.evidence_boundary.trim().is_empty() {
            return Err(Error::SourceField {
                field: "connectors.evidence_boundary",
            });
        }
    }
    Ok(())
}

fn non_substitution_inputs(inputs: &[String]) -> Result<()> {
    for required_input in REQUIRED_NON_SUBSTITUTION_INPUTS {
        if !inputs.iter().any(|input| input == required_input) {
            return Err(Error::SourceField {
                field: "public_production_boundary.non_substitution_inputs",
            });
        }
    }
    Ok(())
}

fn operator_summary_handoff(handoff: &str) -> Result<()> {
    if !handoff.contains("check-connector-readiness-summary.sh --summary")
        || !handoff.contains("default-off live-smoke")
        || !handoff.contains("public-production fail-closed")
    {
        return Err(Error::SourceField {
            field: "operator_summary_handoff",
        });
    }
    Ok(())
}

fn verification_rails(rails: &[String]) -> Result<()> {
    if !rails
        .iter()
        .any(|rail| rail == "scripts/check-release-readiness-boundary-docs.sh")
    {
        return Err(Error::SourceField {
            field: "verification_rails",
        });
    }
    Ok(())
}
#[derive(Clone, Copy)]
pub(super) struct DocText<'a> {
    pub(super) path: &'static str,
    pub(super) text: &'a str,
}

pub(super) fn doc_markers(doc: DocText<'_>, source: &Source) -> Result<()> {
    no_forbidden_markers(doc)?;
    marker_required(doc, UNSUPPORTED_FAIL_CLOSED)?;
    if doc.path == CONNECTOR_MATRIX_DOC_PATH {
        marker_required(doc, PUBLIC_PRODUCTION_READY_FALSE_MARKER)?;
        marker_required(doc, PROMOTION_ELIGIBLE_MARKER)?;
        marker_required(doc, PRODUCTION_SUPPORTED_MARKER)?;
        for connector in &source.connectors {
            owned_marker_required(doc, &connector.name)?;
        }
    }
    if doc.path == PUBLIC_PRODUCTION_PLAN_DOC_PATH {
        marker_required(doc, REQUIRED_BY_DEFAULT_FALSE_MARKER)?;
        marker_required(doc, GATE_NULL_MARKER)?;
    }
    Ok(())
}

fn marker_required(doc: DocText<'_>, marker: &'static str) -> Result<()> {
    if doc.text.contains(marker) {
        Ok(())
    } else {
        Err(Error::MissingMarker {
            path: doc.path,
            marker,
        })
    }
}

fn owned_marker_required(doc: DocText<'_>, marker: &str) -> Result<()> {
    if doc.text.contains(marker) {
        Ok(())
    } else {
        Err(Error::MissingMarker {
            path: doc.path,
            marker: "structured source marker",
        })
    }
}

pub(super) fn no_forbidden_markers(doc: DocText<'_>) -> Result<()> {
    let lowered = doc.text.to_lowercase();
    for marker in FORBIDDEN_RAW_MARKERS {
        if lowered.contains(marker) {
            return Err(Error::ForbiddenMarker {
                path: doc.path,
                marker,
            });
        }
    }
    Ok(())
}
pub(super) fn rendered_source_text(source: &Source) -> String {
    debug_assert!(!FORBIDDEN_RAW_MARKERS.is_empty());
    debug_assert!(!SOURCE_PATH.is_empty());

    let mut text = String::new();
    text.push_str(&source.intro);
    text.push_str(&source.support_status);
    text.push_str(&source.public_production_boundary.status);
    text.push_str(&source.public_production_boundary.gate);
    text.push_str(&source.public_production_boundary.required_completion_rule);
    for connector in &source.connectors {
        text.push_str(&connector.name);
        text.push_str(&connector.supported_slice);
        text.push_str(&connector.evidence_boundary);
        text.push_str(&connector.default_live_access);
        text.push_str(&connector.unsupported_adjacent_capabilities);
    }
    text.push_str(&source.operator_summary_handoff);
    text.push_str(&source.redaction_policy.repo_owned_evidence);
    for marker in &source.redaction_policy.forbidden_repo_material {
        text.push_str(marker);
    }
    for input in &source.public_production_boundary.non_substitution_inputs {
        text.push_str(input);
    }
    text
}
