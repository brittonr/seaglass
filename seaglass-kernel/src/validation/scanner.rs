//! Conservative lexical scanning; unsupported tokens invalidate only trust, not the partial set.

mod operators;
mod state;
mod tokens;

pub(super) fn scan_columns(clause: &str) -> (super::WhereClauseColumnSet, bool) {
    let mut state = state::ScanState::new();
    let mut chars = tokens::Cursor::new(clause);
    while let Some((start, character)) = chars.next() {
        if character.is_whitespace() {
            continue;
        }
        if let Some(is_complete) = chars.skip_comment(character) {
            if !is_complete {
                state.is_complete = false;
                break;
            }
            continue;
        }
        state.prepare_token(character);
        if matches!(character, '\'' | '"' | '`') {
            let Some(quoted) = chars.quoted(character) else {
                state.is_complete = false;
                break;
            };
            state.consume_quoted(character, quoted);
            continue;
        }
        if tokens::is_identifier_start(character) {
            let name = chars.identifier(start);
            state.consume_identifier(state::Identifier {
                name,
                remaining: chars.remaining(),
            });
            continue;
        }
        if state.consume_qualification(character, chars.peek()) {
            continue;
        }
        state.flush_column(character == '(');
        state.finish_qualification();
        if character == ':' {
            state.consume_cast(&mut chars);
            continue;
        }
        if character.is_ascii_digit() || character == '.' {
            state.is_complete &= chars.consume_number(start);
            state.is_expecting_operand = false;
            continue;
        }
        state.consume_operator(character, &mut chars);
    }
    state.finish(clause)
}
