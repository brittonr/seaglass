use super::*;

pub(super) fn rows(text: &str) -> Result<Vec<SupportRow>> {
    debug_assert!(!MATRIX_START.is_empty());
    debug_assert!(!MATRIX_END.is_empty());

    let marker_start = text.find(MATRIX_START).ok_or(Error::MatrixMarkersMissing)?;
    let start = marker_start
        .checked_add(MATRIX_START.len())
        .ok_or(Error::MatrixMarkersMissing)?;
    let end = text
        .get(start..)
        .and_then(|remainder| remainder.find(MATRIX_END))
        .and_then(|relative_end| relative_end.checked_add(start))
        .ok_or(Error::MatrixMarkersMissing)?;
    let matrix = text.get(start..end).ok_or(Error::MatrixMarkersMissing)?;
    let mut rows = Vec::with_capacity(matrix.lines().count());

    for line in matrix.lines() {
        let stripped = line.trim();
        if !stripped.starts_with('|')
            || stripped.starts_with("| ---")
            || stripped.starts_with("| Surface")
        {
            continue;
        }
        let cells = stripped
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect::<Vec<_>>();
        if cells.len() != 4 {
            return Err(Error::MalformedRow {
                line: line.to_string(),
            });
        }
        rows.push(SupportRow {
            surface: cells[0].to_string(),
            label: cells[1].to_string(),
            evidence: cells[2].to_string(),
            handoff: cells[3].to_string(),
        });
    }

    if rows.is_empty() {
        return Err(Error::EmptyMatrix);
    }

    Ok(rows)
}
pub(super) fn backtick_paths(text: &str) -> Vec<String> {
    debug_assert!(text.is_char_boundary(text.len()));
    debug_assert!(BACKTICK_WIDTH > 0);

    let mut paths = Vec::with_capacity(SUPPORT_PATH_TOKEN_CAPACITY);
    let mut rest = text;
    while let Some(start) = rest.find('`') {
        let Some(after_start) = start.checked_add(BACKTICK_WIDTH) else {
            break;
        };
        let Some(after_opening) = rest.get(after_start..) else {
            break;
        };
        rest = after_opening;
        let Some(end) = rest.find('`') else {
            break;
        };
        let token = &rest[..end];
        if ["scripts/", "docs/", "examples/", "openspec/", ".cairn/"]
            .iter()
            .any(|prefix| token.starts_with(prefix))
        {
            paths.push(token.to_string());
        }
        let Some(after_end) = end.checked_add(BACKTICK_WIDTH) else {
            break;
        };
        let Some(after_closing) = rest.get(after_end..) else {
            break;
        };
        rest = after_closing;
    }
    paths
}
