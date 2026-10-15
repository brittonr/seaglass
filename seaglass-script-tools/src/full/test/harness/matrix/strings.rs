#[derive(Debug, Clone, Copy)]
pub(super) struct ParseLookup<'a> {
    pub(super) record: &'a str,
    pub(super) ctx: super::scan::FieldCtx<'a>,
}

#[derive(Debug, Clone, Copy)]
struct NonEmpty<'a> {
    ctx: super::scan::FieldCtx<'a>,
    values: &'a [String],
}

#[derive(Debug, Clone, Copy)]
struct BooleanLookup<'a> {
    line: &'a str,
    ctx: super::scan::FieldCtx<'a>,
}

pub(super) fn array(lookup: ParseLookup<'_>) -> super::Result<Vec<String>> {
    let body = super::scan::array_body(super::scan::FieldLookup {
        text: lookup.record,
        ctx: lookup.ctx,
    })?;
    let values = quoted(body);
    require_non_empty(NonEmpty {
        ctx: lookup.ctx,
        values: &values,
    })?;
    Ok(values)
}

pub(super) fn field(lookup: ParseLookup<'_>) -> super::Result<String> {
    debug_assert!(lookup.record.is_char_boundary(lookup.record.len()));
    debug_assert!(!lookup.ctx.field.is_empty());

    let value = lookup
        .record
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with(lookup.ctx.field))
        .and_then(|line| quoted(line).into_iter().next())
        .ok_or_else(|| super::Error::MissingField {
            context: lookup.ctx.context.to_string(),
            field: lookup.ctx.field,
        })?;
    if value.trim().is_empty() {
        Err(super::Error::EmptyField {
            context: lookup.ctx.context.to_string(),
            field: lookup.ctx.field,
        })
    } else {
        Ok(value)
    }
}

pub(super) fn bool_field(lookup: ParseLookup<'_>) -> super::Result<bool> {
    debug_assert!(lookup.record.is_char_boundary(lookup.record.len()));
    debug_assert!(!lookup.ctx.field.is_empty());

    let line = lookup
        .record
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with(lookup.ctx.field))
        .ok_or_else(|| super::Error::MissingField {
            context: lookup.ctx.context.to_string(),
            field: lookup.ctx.field,
        })?;
    boolean(BooleanLookup {
        line,
        ctx: lookup.ctx,
    })
}

pub(super) fn quoted(text: &str) -> Vec<String> {
    debug_assert!(text.is_char_boundary(text.len()));
    debug_assert!(text.len() >= text.chars().count());

    let mut values = Vec::with_capacity(super::QUOTED_STRING_CAPACITY);
    let mut start = None;
    let mut is_escaped = false;

    for (index, character) in text.char_indices() {
        if let Some(start_index) = start {
            match (is_escaped, character) {
                (true, _) => is_escaped = false,
                (false, '\\') => is_escaped = true,
                (false, '"') => {
                    if let Some(value) = text.get(start_index..index) {
                        values.push(value.to_string());
                    }
                    start = None;
                }
                (false, _) => {}
            }
            continue;
        }

        if character == '"' {
            start = index.checked_add(character.len_utf8());
        }
    }

    values
}

fn boolean(lookup: BooleanLookup<'_>) -> super::Result<bool> {
    let Some(raw) = lookup.line.strip_prefix(lookup.ctx.field) else {
        return Err(super::Error::MissingField {
            context: lookup.ctx.context.to_string(),
            field: lookup.ctx.field,
        });
    };
    let value = raw.trim().trim_end_matches(',').trim();
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(super::Error::InvalidBooleanField {
            context: lookup.ctx.context.to_string(),
            field: lookup.ctx.field,
        }),
    }
}

fn require_non_empty(check: NonEmpty<'_>) -> super::Result<()> {
    if check.values.is_empty() || check.values.iter().any(|value| value.trim().is_empty()) {
        Err(super::Error::EmptyField {
            context: check.ctx.context.to_string(),
            field: check.ctx.field,
        })
    } else {
        Ok(())
    }
}
