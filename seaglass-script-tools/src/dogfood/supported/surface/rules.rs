use super::*;
use std::os::unix::fs::PermissionsExt;

pub(super) fn rows(repo_root: &std::path::Path, rows: &[SupportRow]) -> Result<()> {
    for row in rows {
        if !VALID_LABELS.contains(&row.label.as_str()) {
            return Err(Error::UnknownLabel {
                label: row.label.clone(),
                surface: row.surface.clone(),
            });
        }
        if row.label == "supported" {
            validate_row_evidence(repo_root, row)?;
        }
    }

    Ok(())
}

fn validate_row_evidence(repo_root: &std::path::Path, row: &SupportRow) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert_eq!(row.label, "supported");

    if row.evidence.is_empty() || matches!(row.evidence.as_str(), "TBD" | "none") {
        return Err(Error::MissingEvidence {
            surface: row.surface.clone(),
        });
    }
    if row.handoff.is_empty() || matches!(row.handoff.as_str(), "TBD" | "none") {
        return Err(Error::MissingHandoff {
            surface: row.surface.clone(),
        });
    }
    if !["scripts/", "docs/", "examples/", "cargo test", "archived"]
        .iter()
        .any(|token| row.evidence.contains(token))
    {
        return Err(Error::UnlinkedEvidence {
            surface: row.surface.clone(),
        });
    }

    for raw_path in parse::backtick_paths(&row.evidence) {
        let trimmed = raw_path.trim_end_matches([';', ',', '.', ':']);
        let path = repo_root.join(trimmed);
        if !path.exists() {
            return Err(Error::MissingEvidencePath {
                path: raw_path,
                surface: row.surface.clone(),
            });
        }
        if trimmed.starts_with("scripts/")
            && !path.is_dir()
            && path
                .metadata()
                .map(|m| m.permissions().mode() & 0o111 == 0)
                .unwrap_or(true)
        {
            return Err(Error::ScriptEvidenceNotExecutable {
                path: trimmed.to_string(),
                surface: row.surface.clone(),
            });
        }
    }

    if row.evidence.contains("archived")
        && !row.evidence.contains("openspec/changes/archive/")
        && !row.evidence.contains(".cairn/archive/")
    {
        let has_archive_match = ["openspec/changes/archive", ".cairn/archive"]
            .into_iter()
            .map(|archive_root| repo_root.join(archive_root))
            .filter_map(|archive_root| std::fs::read_dir(archive_root).ok())
            .flat_map(|entries| entries.flatten())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .any(|name| {
                ["headless", "output-path", "generated-artifact", "ui-parity"]
                    .iter()
                    .any(|part| name.contains(part))
            });
        if !has_archive_match {
            return Err(Error::MissingArchiveEvidence {
                surface: row.surface.clone(),
            });
        }
    }

    Ok(())
}
pub(super) fn required_fragments(rows: &[SupportRow]) -> Result<()> {
    for fragment in REQUIRED_SURFACE_FRAGMENTS {
        if !rows.iter().any(|row| row.surface.contains(fragment)) {
            return Err(Error::MissingRequiredSurface { fragment });
        }
    }
    Ok(())
}
