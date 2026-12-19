//! XLSX ZIP preflight before calamine inflates XML and shared strings.

use std::io::{Read, Seek};
use polars::prelude::{PolarsError, PolarsResult};
use super::model::ExcelImportLimits;

const MAX_XLSX_ENTRIES: usize = 512;
const MAX_XLSX_EXPANDED_BYTES: u64 = 128 * 1_048_576;
const MAX_XLSX_ARCHIVE_MIB: u64 = 64;

fn invalid(reason: impl Into<String>) -> PolarsError {
    PolarsError::ComputeError(reason.into().into())
}

pub(super) fn xlsx_limits(mut limits: ExcelImportLimits) -> ExcelImportLimits {
    limits.max_workbook_mib = limits.max_workbook_mib.min(MAX_XLSX_ARCHIVE_MIB);
    limits
}

/// Check central-directory size claims and *actual* streamed expanded bytes.
/// Never trust compressed sizes alone: a small ZIP entry may inflate enormously.
/// No entry content is retained and names are not used as filesystem paths.
pub(super) fn preflight_xlsx_archive<R: Read + Seek>(reader: R) -> PolarsResult<()> {
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|error| invalid(format!("Invalid XLSX ZIP container: {error}")))?;
    if archive.len() > MAX_XLSX_ENTRIES {
        return Err(invalid("XLSX ZIP entry budget exceeded"));
    }
    let mut remaining = MAX_XLSX_EXPANDED_BYTES;
    let mut saw_content_types = false;
    let mut saw_workbook = false;
    for index in 0..archive.len() {
        let entry = archive.by_index(index)
            .map_err(|error| invalid(format!("Invalid XLSX ZIP entry: {error}")))?;
        if entry.size() > remaining {
            return Err(invalid("XLSX ZIP expanded-byte budget exceeded"));
        }
        if entry.name() == "[Content_Types].xml" { saw_content_types = true; }
        if entry.name() == "xl/workbook.xml" { saw_workbook = true; }
        let bytes = std::io::copy(&mut entry.take(remaining.saturating_add(1)), &mut std::io::sink())
            .map_err(|error| invalid(format!("Failed to validate XLSX ZIP entry: {error}")))?;
        if bytes > remaining {
            return Err(invalid("XLSX ZIP expanded-byte budget exceeded"));
        }
        remaining -= bytes;
    }
    if !saw_content_types || !saw_workbook {
        return Err(invalid("XLSX ZIP is missing mandatory workbook parts"));
    }
    Ok(())
}
