mod cases;
pub mod model;
mod selfcheck;

pub type Result<T> = std::result::Result<T, model::Error>;

const SUCCESS_MESSAGE: &str = "connector promotion Cairn template passed";
const FIRST_CASE_INDEX: usize = 0;

pub fn success_message() -> &'static str {
    SUCCESS_MESSAGE
}

pub fn check(repo_root: &std::path::Path) -> Result<model::Report> {
    let template_path = repo_root.join(cases::TEMPLATE_PATH);
    let template_text = read_required_file(&template_path, cases::TEMPLATE_PATH)?;
    source_has_markers(&template_text)?;

    for case in cases::CONNECTOR_CASES {
        case_has_markers(&template_text, case)?;
        let instance = active_instance(repo_root, case)?;
        validate(&instance)?;
    }

    Ok(model::Report {
        template_path: cases::TEMPLATE_PATH,
        connector_count: cases::CONNECTOR_CASES.len(),
    })
}

pub fn validate(instance: &model::Instance) -> Result<()> {
    debug_assert!(instance.evidence_families.len() <= cases::MAX_EVIDENCE_FAMILY_COUNT);
    debug_assert!(instance.unsupported_boundaries.len() <= cases::MAX_UNSUPPORTED_BOUNDARY_COUNT);
    debug_assert!(instance.owner_input_fields.len() <= cases::MAX_OWNER_INPUT_FIELD_COUNT);

    if instance.connector_id.trim().is_empty() {
        return Err(model::Error::MissingField {
            connector_id: instance.connector_id.clone(),
            field: "connector_id",
        });
    }
    if instance.promotion_schema.trim().is_empty() {
        return Err(model::Error::MissingField {
            connector_id: instance.connector_id.clone(),
            field: "promotion_schema",
        });
    }
    if instance.checker_command.trim().is_empty() {
        return Err(model::Error::MissingField {
            connector_id: instance.connector_id.clone(),
            field: "checker_command",
        });
    }
    if instance.non_promotion_defaults.production_supported
        || instance.non_promotion_defaults.eligible_for_promotion
    {
        return Err(model::Error::PrematureSupportDefaults {
            connector_id: instance.connector_id.clone(),
        });
    }
    for family in families(&instance.connector_id)? {
        if !contains_value(&instance.evidence_families, family) {
            return Err(model::Error::MissingEvidenceFamily {
                connector_id: instance.connector_id.clone(),
                family,
            });
        }
    }
    if instance.unsupported_boundaries.is_empty() {
        return Err(model::Error::MissingField {
            connector_id: instance.connector_id.clone(),
            field: "unsupported_boundaries",
        });
    }
    if instance.owner_input_fields.is_empty() {
        return Err(model::Error::MissingField {
            connector_id: instance.connector_id.clone(),
            field: "owner_input_fields",
        });
    }
    artifact_coverage(&instance.connector_id, &instance.artifacts)
}

pub fn self_test() -> Result<()> {
    selfcheck::run()
}

fn source_has_markers(text: &str) -> Result<()> {
    debug_assert!(!text.is_empty());
    debug_assert!(!cases::TEMPLATE_MARKERS.is_empty());

    for marker in cases::TEMPLATE_MARKERS {
        if !text.contains(*marker) {
            return Err(model::Error::MissingTemplateMarker {
                marker: (*marker).to_owned(),
            });
        }
    }
    Ok(())
}

fn case_has_markers(text: &str, case: &cases::Case<'_>) -> Result<()> {
    debug_assert!(!text.is_empty());
    debug_assert!(!case.evidence_families.is_empty());

    for marker in [
        case.connector_id,
        case.display_name,
        case.active_change_slug,
        case.promotion_schema,
        case.checker_command,
    ] {
        if !text.contains(marker) {
            return Err(model::Error::MissingTemplateMarker {
                marker: marker.to_owned(),
            });
        }
    }
    for marker in case
        .evidence_families
        .iter()
        .chain(case.unsupported_boundaries.iter())
        .chain(case.owner_input_fields.iter())
    {
        if !text.contains(*marker) {
            return Err(model::Error::MissingTemplateMarker {
                marker: (*marker).to_owned(),
            });
        }
    }
    Ok(())
}

fn active_instance(repo_root: &std::path::Path, case: &cases::Case<'_>) -> Result<model::Instance> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!case.connector_id.is_empty());

    let base = repo_root
        .join(cases::ACTIVE_CHANGE_DIR)
        .join(case.active_change_slug);
    let artifacts = model::Coverage {
        proposal: file_contains_all(&base.join("proposal.md"), cases::PROPOSAL_MARKERS)?,
        design: file_contains_all(&base.join("design.md"), cases::DESIGN_MARKERS)?,
        tasks: file_contains_all(&base.join("tasks.md"), cases::TASK_MARKERS)?,
        spec: file_contains_all(&base.join(cases::PLUGIN_SPEC_PATH), cases::SPEC_MARKERS)?,
        blocker: file_contains_all(
            &base.join("evidence/drain-blocker.md"),
            cases::BLOCKER_MARKERS,
        )?,
        review_index: file_contains_all(
            &base.join("evidence/review-index.md"),
            cases::REVIEW_INDEX_MARKERS,
        )?,
    };
    Ok(instance_from(case, artifacts))
}

fn instance_from(case: &cases::Case<'_>, artifacts: model::Coverage) -> model::Instance {
    model::Instance {
        connector_id: case.connector_id.to_owned(),
        promotion_schema: case.promotion_schema.to_owned(),
        checker_command: case.checker_command.to_owned(),
        evidence_families: case
            .evidence_families
            .iter()
            .map(|family| (*family).to_owned())
            .collect(),
        unsupported_boundaries: case
            .unsupported_boundaries
            .iter()
            .map(|boundary| (*boundary).to_owned())
            .collect(),
        owner_input_fields: case
            .owner_input_fields
            .iter()
            .map(|field| (*field).to_owned())
            .collect(),
        non_promotion_defaults: model::Defaults {
            production_supported: false,
            eligible_for_promotion: false,
        },
        artifacts,
    }
}

fn artifact_coverage(connector_id: &str, artifacts: &model::Coverage) -> Result<()> {
    for (is_present, artifact) in [
        (artifacts.proposal, "proposal"),
        (artifacts.design, "design"),
        (artifacts.tasks, "tasks"),
        (artifacts.spec, "spec"),
        (artifacts.blocker, "blocker"),
        (artifacts.review_index, "review_index"),
    ] {
        if !is_present {
            return Err(model::Error::MissingArtifactCoverage {
                connector_id: connector_id.to_owned(),
                artifact,
            });
        }
    }
    Ok(())
}

fn families(connector_id: &str) -> Result<&'static [&'static str]> {
    match connector_id {
        "s3-object-store" => Ok(cases::S3_EVIDENCE_FAMILIES),
        "http-webhook" => Ok(cases::HTTP_EVIDENCE_FAMILIES),
        "postgres-database" => Ok(cases::POSTGRES_EVIDENCE_FAMILIES),
        _ => Err(model::Error::MissingField {
            connector_id: connector_id.to_owned(),
            field: "known_connector_id",
        }),
    }
}

fn complete_artifacts() -> model::Coverage {
    model::Coverage {
        proposal: true,
        design: true,
        tasks: true,
        spec: true,
        blocker: true,
        review_index: true,
    }
}

fn contains_value(values: &[String], expected: &str) -> bool {
    values.iter().any(|value| value == expected)
}

fn file_contains_all(path: &std::path::Path, markers: &[&str]) -> Result<bool> {
    let display_path = path.display().to_string();
    let content = std::fs::read_to_string(path).map_err(|error| model::Error::Read {
        path: display_path,
        message: error.to_string(),
    })?;
    Ok(markers.iter().all(|marker| content.contains(*marker)))
}

fn read_required_file(path: &std::path::Path, display_path: &str) -> Result<String> {
    if !path.is_file() {
        return Err(model::Error::MissingTemplate {
            path: display_path.to_owned(),
        });
    }
    std::fs::read_to_string(path).map_err(|error| model::Error::Read {
        path: display_path.to_owned(),
        message: error.to_string(),
    })
}

#[cfg(test)]
mod tests;
