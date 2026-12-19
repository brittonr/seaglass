pub(super) fn validate_active_change_deletion_policy(
    input: &super::ActiveChangeDeletionPolicyInput<'_>,
) -> super::Result<()> {
    if input.require_no_active_changes && !input.active_changes.is_empty() {
        return Err(super::Error::ActiveChangesRemain {
            changes: input.active_changes.join(","),
        });
    }
    Ok(())
}

pub(super) fn validate_names(input: &super::NamingPolicy<'_>) -> super::Result<()> {
    for archive in input.archive_names {
        validate_name(archive)?;
    }
    Ok(())
}

pub(super) fn validate_materialization(
    input: &super::MaterializationPolicy<'_>,
) -> super::Result<usize> {
    let accepted_specs = accepted_specs_by_path(input.accepted_specs);
    let mut materialized_requirement_count = 0usize;
    for archive_spec in input.delta_specs {
        if !matches_prefix(&archive_spec.archive_name, input.archive_name_prefix) {
            continue;
        }
        materialized_requirement_count +=
            validate_delta_materialization(archive_spec, &accepted_specs)?;
    }
    Ok(materialized_requirement_count)
}

fn validate_delta_materialization(
    archive_spec: &super::DeltaSpec,
    accepted_specs: &std::collections::BTreeMap<String, &str>,
) -> super::Result<usize> {
    debug_assert!(!archive_spec.archive_name.is_empty());
    debug_assert!(!archive_spec.relative_spec_path.is_empty());

    let expected_ids = requirement_ids(&archive_spec.content);
    if expected_ids.is_empty() {
        return Ok(0);
    }
    let Some(accepted_content) = accepted_specs.get(&archive_spec.relative_spec_path) else {
        return Err(super::Error::MissingAcceptedSpec {
            archive: archive_spec.archive_name.clone(),
            relative_spec_path: archive_spec.relative_spec_path.clone(),
        });
    };
    let mut materialized_requirement_count = 0usize;
    for requirement_id in expected_ids {
        if !accepted_content.contains(&format!("r[{requirement_id}]")) {
            return Err(super::Error::MissingMaterializedRequirement {
                archive: archive_spec.archive_name.clone(),
                relative_spec_path: archive_spec.relative_spec_path.clone(),
                requirement_id,
            });
        }
        materialized_requirement_count += 1;
    }
    Ok(materialized_requirement_count)
}

pub(super) fn validate_stale_reference_scan_policy(
    input: &super::StalePolicy<'_>,
) -> super::Result<()> {
    for accepted_spec in input.accepted_specs {
        validate_durable_spec_markers(accepted_spec)?;
    }
    Ok(())
}

fn matches_prefix(archive: &str, prefix: &Option<String>) -> bool {
    prefix
        .as_ref()
        .is_some_and(|value| archive.starts_with(value))
}

fn validate_name(archive: &str) -> super::Result<()> {
    if archive.starts_with(super::EPOCH_ARCHIVE_PREFIX) {
        return Err(super::Error::EpochArchiveName {
            archive: archive.to_string(),
        });
    }
    if !has_date_prefixed_name(archive) {
        return Err(super::Error::InvalidArchiveDateName {
            archive: archive.to_string(),
        });
    }
    Ok(())
}

fn has_date_prefixed_name(archive: &str) -> bool {
    let bytes = archive.as_bytes();
    let Some(minimum_name_len) = super::DATE_PREFIX_LEN.checked_add(super::MIN_CHANGE_NAME_LEN)
    else {
        return false;
    };
    if bytes.len() < minimum_name_len {
        return false;
    }
    all_ascii_digits(&bytes[super::YEAR_START..super::YEAR_END])
        && bytes[super::FIRST_DASH] == b'-'
        && all_ascii_digits(&bytes[super::MONTH_START..super::MONTH_END])
        && bytes[super::SECOND_DASH] == b'-'
        && all_ascii_digits(&bytes[super::DAY_START..super::DAY_END])
        && bytes[super::THIRD_DASH] == b'-'
}

fn all_ascii_digits(bytes: &[u8]) -> bool {
    bytes.iter().all(u8::is_ascii_digit)
}

fn accepted_specs_by_path(
    specs: &[super::AcceptedSpecInput],
) -> std::collections::BTreeMap<String, &str> {
    specs
        .iter()
        .map(|spec| (spec.relative_spec_path.clone(), spec.content.as_str()))
        .collect()
}

fn requirement_ids(content: &str) -> std::collections::BTreeSet<String> {
    debug_assert!(content.is_char_boundary(content.len()));
    debug_assert!(!super::REQUIREMENT_PREFIX.is_empty());

    let mut ids = std::collections::BTreeSet::new();
    let mut rest = content;
    while let Some(start) = rest.find(super::REQUIREMENT_PREFIX) {
        let Some(after_prefix_start) = start.checked_add(super::REQUIREMENT_PREFIX.len()) else {
            break;
        };
        let Some(after_prefix) = rest.get(after_prefix_start..) else {
            break;
        };
        let Some(end) = after_prefix.find(super::REQUIREMENT_SUFFIX) else {
            break;
        };
        let Some(id) = after_prefix.get(..end) else {
            break;
        };
        if !id.trim().is_empty() {
            ids.insert(id.to_string());
        }
        let Some(after_suffix_start) = end.checked_add(super::REQUIREMENT_SUFFIX.len_utf8()) else {
            break;
        };
        let Some(after_suffix) = after_prefix.get(after_suffix_start..) else {
            break;
        };
        rest = after_suffix;
    }
    ids
}

fn validate_durable_spec_markers(spec: &super::AcceptedSpecInput) -> super::Result<()> {
    for marker in super::FORBIDDEN_DURABLE_SPEC_MARKERS {
        if spec.content.contains(marker) {
            return Err(super::Error::DurableSpecForbiddenMarker {
                relative_spec_path: spec.relative_spec_path.clone(),
                marker,
            });
        }
    }
    validate_durable_spec_line_markers(spec)
}

fn validate_durable_spec_line_markers(spec: &super::AcceptedSpecInput) -> super::Result<()> {
    for (index, line) in spec.content.lines().enumerate() {
        let text = without_list_bullet(line);
        let Some(marker) = super::FORBIDDEN_DURABLE_SPEC_LINE_PREFIXES
            .iter()
            .find(|marker| text.starts_with(**marker))
        else {
            continue;
        };
        return Err(super::Error::DurableSpecForbiddenLineMarker {
            relative_spec_path: spec.relative_spec_path.clone(),
            line: index.saturating_add(super::FIRST_LINE_NUMBER),
            marker,
        });
    }
    Ok(())
}

fn without_list_bullet(line: &str) -> &str {
    let trimmed = line.trim_start();
    super::LIST_BULLETS
        .iter()
        .find_map(|bullet| trimmed.strip_prefix(bullet))
        .map_or(trimmed, str::trim_start)
}

/// Archived task lists must not point at `.cairn/changes/`: that directory is emptied when the
/// change is archived, so such a reference names evidence that no longer exists there.
pub(super) fn validate_archived_task_references(
    input: &super::ArchivedTasksPolicy<'_>,
) -> super::Result<()> {
    for tasks in input.archived_tasks {
        debug_assert!(!tasks.archive_name.is_empty());
        let reference = tasks
            .content
            .lines()
            .position(|line| line.contains(super::ACTIVE_CHANGE_REFERENCE));
        if let Some(index) = reference {
            return Err(super::Error::ArchivedTasksActiveChangeReference {
                archive: tasks.archive_name.clone(),
                line: index.saturating_add(super::FIRST_LINE_NUMBER),
            });
        }
    }
    Ok(())
}
