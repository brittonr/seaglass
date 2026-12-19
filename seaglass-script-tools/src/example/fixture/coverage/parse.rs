pub(super) fn read_manifest(repo_root: &std::path::Path) -> super::Result<String> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!super::REQUIRED_MANIFEST_TOKENS.is_empty());

    let manifest =
        std::fs::read_to_string(repo_root.join(super::MANIFEST_PATH)).map_err(|source| {
            super::Error::ReadFile {
                path: super::MANIFEST_PATH,
                source,
            }
        })?;
    for token in super::REQUIRED_MANIFEST_TOKENS {
        if !manifest.contains(token) {
            return Err(super::Error::MissingManifestToken { token });
        }
    }
    Ok(manifest)
}

pub(super) fn manifest_entries(manifest: &str) -> super::Result<Vec<super::Entry>> {
    debug_assert!(!manifest.is_empty());
    debug_assert!(!super::ENTRY_LINE_PREFIX.is_empty());

    let mut entries = Vec::with_capacity(manifest.lines().count());
    for (index, line) in manifest.lines().enumerate() {
        let trimmed = line.trim();
        if !trimmed.starts_with(super::ENTRY_LINE_PREFIX) {
            continue;
        }
        let line_number = index
            .checked_add(super::FIRST_LINE_NUMBER)
            .ok_or(super::Error::LineNumberOverflow)?;
        entries.push(entry_line(trimmed, line_number)?);
    }
    if entries.is_empty() {
        return Err(super::Error::EmptyManifest);
    }
    Ok(entries)
}

fn entry_line(line: &str, line_number: usize) -> super::Result<super::Entry> {
    debug_assert!(!line.is_empty());
    debug_assert!(line_number > 0);
    debug_assert!(line.starts_with(super::ENTRY_LINE_PREFIX));

    let path = required_field(line, line_number, super::PATH_FIELD)?;
    let coverage = required_field(line, line_number, super::COVERAGE_FIELD)?;
    let expected_outcome = required_field(line, line_number, super::EXPECTED_OUTCOME_FIELD)?;
    let execution = required_field(line, line_number, super::EXECUTION_FIELD)?;
    let oracle_level = required_field(line, line_number, super::ORACLE_LEVEL_FIELD)?;
    let rail = required_field(line, line_number, super::RAIL_FIELD)?;
    let reason = required_field(line, line_number, super::REASON_FIELD)?;
    Ok(super::Entry {
        path,
        coverage,
        expected_outcome,
        execution,
        oracle_level,
        rail,
        reason,
    })
}

fn required_field(line: &str, line_number: usize, field: &'static str) -> super::Result<String> {
    debug_assert!(!line.is_empty());
    debug_assert!(line_number > 0);
    debug_assert!(!field.is_empty());

    let marker = format!("{field} = \"");
    let marker_start = line.find(&marker).ok_or(super::Error::MissingField {
        line: line_number,
        field,
    })?;
    let value_start =
        marker_start
            .checked_add(marker.len())
            .ok_or(super::Error::FieldOffsetOverflow {
                line: line_number,
                field,
            })?;
    let rest = &line[value_start..];
    let value_end = rest.find('"').ok_or(super::Error::MissingField {
        line: line_number,
        field,
    })?;
    let value = rest[..value_end].to_string();
    if value.is_empty() {
        return Err(super::Error::EmptyField {
            line: line_number,
            field,
        });
    }
    Ok(value)
}
