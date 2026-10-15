#[derive(Debug, Clone, Copy)]
pub(super) struct FieldCtx<'a> {
    pub(super) context: &'a str,
    pub(super) field: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct FieldLookup<'a> {
    pub(super) text: &'a str,
    pub(super) ctx: FieldCtx<'a>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct BlockLookup<'a> {
    pub(super) body: &'a str,
    pub(super) ctx: FieldCtx<'a>,
}

#[derive(Debug, Clone, Copy)]
struct Delimiters {
    open: char,
    close: char,
}

#[derive(Debug, Clone, Copy)]
struct BalanceLookup<'a> {
    text: &'a str,
    delims: Delimiters,
    ctx: FieldCtx<'a>,
}

#[derive(Debug, Clone, Copy)]
struct SliceLookup<'a> {
    text: &'a str,
    inner_start: Option<usize>,
    end: usize,
    ctx: FieldCtx<'a>,
}

pub(super) fn array_body(lookup: FieldLookup<'_>) -> super::Result<&str> {
    debug_assert!(!lookup.ctx.field.is_empty());
    debug_assert!(lookup.text.is_char_boundary(lookup.text.len()));

    let start = field_start(lookup).ok_or_else(|| super::Error::MissingField {
        context: lookup.ctx.context.to_string(),
        field: lookup.ctx.field,
    })?;
    let after_field_index_bytes = start
        .checked_add(lookup.ctx.field.len())
        .ok_or_else(|| unbalanced_field(lookup.ctx))?;
    let after_field = lookup
        .text
        .get(after_field_index_bytes..)
        .ok_or_else(|| unbalanced_field(lookup.ctx))?;
    let bracket_start = after_field
        .find('[')
        .ok_or_else(|| super::Error::MissingField {
            context: lookup.ctx.context.to_string(),
            field: lookup.ctx.field,
        })?;
    let array = after_field
        .get(bracket_start..)
        .ok_or_else(|| unbalanced_field(lookup.ctx))?;
    balanced_inner(BalanceLookup {
        text: array,
        delims: Delimiters {
            open: '[',
            close: ']',
        },
        ctx: lookup.ctx,
    })
}

pub(super) fn record_blocks(lookup: BlockLookup<'_>) -> super::Result<Vec<&str>> {
    debug_assert!(!lookup.ctx.field.is_empty());
    debug_assert!(lookup.body.is_char_boundary(lookup.body.len()));

    let mut blocks = Vec::with_capacity(super::NICKEL_BLOCK_CAPACITY);
    let mut depth = 0usize;
    let mut start = None;
    let mut is_inside_string = false;
    let mut is_escaped = false;

    for (index, character) in lookup.body.char_indices() {
        if is_inside_string {
            update_string_state(character, &mut is_inside_string, &mut is_escaped);
            continue;
        }

        match character {
            '"' => is_inside_string = true,
            '{' => {
                if depth == 0 {
                    start = Some(index);
                }
                depth = depth
                    .checked_add(1)
                    .ok_or_else(|| unbalanced_field(lookup.ctx))?;
            }
            '}' => {
                if depth == 0 {
                    return Err(unbalanced_field(lookup.ctx));
                }
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| unbalanced_field(lookup.ctx))?;
                if depth == 0 {
                    let start_index = start.ok_or_else(|| unbalanced_field(lookup.ctx))?;
                    blocks.push(
                        lookup
                            .body
                            .get(start_index..=index)
                            .ok_or_else(|| unbalanced_field(lookup.ctx))?,
                    );
                    start = None;
                }
            }
            _ => {}
        }
    }

    if depth != 0 {
        return Err(unbalanced_field(lookup.ctx));
    }

    Ok(blocks)
}

fn balanced_inner(lookup: BalanceLookup<'_>) -> super::Result<&str> {
    debug_assert_ne!(lookup.delims.open, lookup.delims.close);
    debug_assert!(!lookup.ctx.field.is_empty());

    let mut depth = 0usize;
    let mut inner_start = None;
    let mut is_inside_string = false;
    let mut is_escaped = false;

    for (index, character) in lookup.text.char_indices() {
        if is_inside_string {
            update_string_state(character, &mut is_inside_string, &mut is_escaped);
            continue;
        }
        match character {
            '"' => is_inside_string = true,
            c if c == lookup.delims.open => {
                if depth == 0 {
                    inner_start = Some(open_inner_start(index, character, lookup.ctx)?);
                }
                depth = depth
                    .checked_add(1)
                    .ok_or_else(|| unbalanced_field(lookup.ctx))?;
            }
            c if c == lookup.delims.close => {
                depth = close_balanced_depth(depth, lookup.ctx)?;
                if depth == 0 {
                    return balanced_slice(SliceLookup {
                        text: lookup.text,
                        inner_start,
                        end: index,
                        ctx: lookup.ctx,
                    });
                }
            }
            _ => {}
        }
    }

    Err(unbalanced_field(lookup.ctx))
}

fn update_string_state(character: char, is_inside_string: &mut bool, is_escaped: &mut bool) {
    debug_assert!(*is_inside_string);
    debug_assert_ne!(character, '\0');

    match (*is_escaped, character) {
        (true, _) => *is_escaped = false,
        (false, '\\') => *is_escaped = true,
        (false, '"') => *is_inside_string = false,
        (false, _) => {}
    }
}

fn open_inner_start(index: usize, character: char, ctx: FieldCtx<'_>) -> super::Result<usize> {
    debug_assert!(!ctx.context.is_empty());
    debug_assert!(!ctx.field.is_empty());

    index
        .checked_add(character.len_utf8())
        .ok_or_else(|| unbalanced_field(ctx))
}

fn close_balanced_depth(depth: usize, ctx: FieldCtx<'_>) -> super::Result<usize> {
    debug_assert!(!ctx.context.is_empty());
    debug_assert!(!ctx.field.is_empty());

    if depth == 0 {
        return Err(unbalanced_field(ctx));
    }
    depth.checked_sub(1).ok_or_else(|| unbalanced_field(ctx))
}

fn balanced_slice(lookup: SliceLookup<'_>) -> super::Result<&str> {
    debug_assert!(lookup.text.is_char_boundary(lookup.end));
    debug_assert!(!lookup.ctx.field.is_empty());

    let start = lookup
        .inner_start
        .ok_or_else(|| unbalanced_field(lookup.ctx))?;
    lookup
        .text
        .get(start..lookup.end)
        .ok_or_else(|| unbalanced_field(lookup.ctx))
}

fn unbalanced_field(ctx: FieldCtx<'_>) -> super::Error {
    debug_assert!(!ctx.context.is_empty());
    debug_assert!(!ctx.field.is_empty());

    super::Error::UnbalancedField {
        context: ctx.context.to_string(),
        field: ctx.field,
    }
}

fn field_start(lookup: FieldLookup<'_>) -> Option<usize> {
    let mut cursor_index_bytes = 0usize;
    for line in lookup.text.split_inclusive('\n') {
        let leading = line.len().checked_sub(line.trim_start().len())?;
        if line.get(leading..)?.starts_with(lookup.ctx.field) {
            return cursor_index_bytes.checked_add(leading);
        }
        cursor_index_bytes = cursor_index_bytes.checked_add(line.len())?;
    }
    None
}
