pub(super) struct Replacement<'a> {
    pub(super) matrix_doc: &'a str,
    pub(super) begin_marker: &'a str,
    pub(super) end_marker: &'a str,
    pub(super) rendered: &'a str,
}

pub(super) struct Search<'a> {
    pub(super) matrix_doc: &'a str,
    pub(super) begin_marker: &'a str,
    pub(super) end_marker: &'a str,
}

pub(super) fn replace(input: Replacement<'_>) -> crate::connector_script_checks::Result<String> {
    debug_assert!(!input.begin_marker.is_empty());
    debug_assert!(!input.end_marker.is_empty());

    let start = input.matrix_doc.find(input.begin_marker).ok_or_else(|| {
        format!(
            "connector readiness matrix missing generated begin marker: {}",
            input.begin_marker
        )
    })?;
    let after_start = start
        .checked_add(input.begin_marker.len())
        .ok_or_else(|| "generated begin marker offset overflowed".to_string())?;
    let rest = input
        .matrix_doc
        .get(after_start..)
        .ok_or_else(|| "generated begin marker offset was invalid".to_string())?;
    let end_relative = rest.find(input.end_marker).ok_or_else(|| {
        format!(
            "connector readiness matrix missing generated end marker: {}",
            input.end_marker
        )
    })?;
    let end = after_start
        .checked_add(end_relative)
        .and_then(|offset| offset.checked_add(input.end_marker.len()))
        .ok_or_else(|| "generated end marker offset overflowed".to_string())?;
    let mut updated = String::new();
    updated.push_str(
        input
            .matrix_doc
            .get(..start)
            .ok_or_else(|| "generated begin marker offset was invalid".to_string())?,
    );
    updated.push_str(input.rendered);
    updated.push_str(
        input
            .matrix_doc
            .get(end..)
            .ok_or_else(|| "generated end marker offset was invalid".to_string())?,
    );
    Ok(updated)
}

pub(super) fn extract(input: Search<'_>) -> crate::connector_script_checks::Result<String> {
    debug_assert!(!input.begin_marker.is_empty());
    debug_assert!(!input.end_marker.is_empty());

    let start = input.matrix_doc.find(input.begin_marker).ok_or_else(|| {
        format!(
            "connector readiness matrix missing generated begin marker: {}",
            input.begin_marker
        )
    })?;
    let after_start = start
        .checked_add(input.begin_marker.len())
        .ok_or_else(|| "generated begin marker offset overflowed".to_string())?;
    let rest = input
        .matrix_doc
        .get(after_start..)
        .ok_or_else(|| "generated begin marker offset was invalid".to_string())?;
    let end_relative = rest.find(input.end_marker).ok_or_else(|| {
        format!(
            "connector readiness matrix missing generated end marker: {}",
            input.end_marker
        )
    })?;
    let end = after_start
        .checked_add(end_relative)
        .and_then(|offset| offset.checked_add(input.end_marker.len()))
        .ok_or_else(|| "generated end marker offset overflowed".to_string())?;
    Ok(input
        .matrix_doc
        .get(start..end)
        .ok_or_else(|| "generated marker range was invalid".to_string())?
        .to_string())
}
