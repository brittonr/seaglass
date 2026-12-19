//! Map diagnostics from the contract-wrapped program back to the authored source.
//!
//! `nickel-eval` evaluates `let __nickel_eval_contract__ = <contract> in\n(<source>) | ...`,
//! so every location in the authored file is shifted down by the contract's lines, and
//! its first line also one column right by the opening parenthesis.

/// What the wrapper appends after the authored source.
const WRAPPER_TAIL: &str = ") | __nickel_eval_contract__.";

/// Where the wrapper put the authored source.
pub(crate) struct WrapperLayout<'a> {
    /// The authored source's diagnostic name (its path as displayed).
    pub(crate) label: &'a str,
    /// Lines the wrapper places before the authored source.
    pub(crate) lead_lines: u32,
}

/// Lines the wrapper places before the authored source for `contract`.
pub(crate) fn lead_lines(contract: &str) -> u32 {
    let contract_newlines = contract.bytes().filter(|byte| *byte == b'\n').count();
    // A contract beyond u32 lines cannot be evaluated; report locations unchanged.
    u32::try_from(contract_newlines).map_or(0, |lines| lines.saturating_add(1))
}

/// A 1-based line and column in a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Position {
    line_number: u32,
    column_number: u32,
}

/// Rewrite the authored source's locations in `error`.
pub(crate) fn authored_error(
    error: radicle_nickel_eval::NickelError,
    layout: &WrapperLayout<'_>,
) -> radicle_nickel_eval::NickelError {
    debug_assert!(!layout.label.is_empty(), "the authored source has a diagnostic name");
    let variant = std::mem::discriminant(&error);
    let relocate = |location: &mut Option<radicle_nickel_eval::SourceLocation>| {
        let Some(location) = location.as_mut().filter(|location| location.file.as_deref() == Some(layout.label)) else {
            return;
        };
        let wrapped = Position { line_number: location.line, column_number: location.col };
        if let Some(authored) = authored_position(wrapped, layout.lead_lines) {
            location.line = authored.line_number;
            location.col = authored.column_number;
        }
    };
    let mapped = match error {
        radicle_nickel_eval::NickelError::Evaluation { message, mut location, diagnostic_context } => {
            relocate(&mut location);
            radicle_nickel_eval::NickelError::Evaluation {
                message: authored_message(&message, layout),
                location,
                diagnostic_context,
            }
        }
        radicle_nickel_eval::NickelError::ContractViolation { message, contract, mut location, diagnostic_context } => {
            relocate(&mut location);
            radicle_nickel_eval::NickelError::ContractViolation {
                message: authored_message(&message, layout),
                contract,
                location,
                diagnostic_context,
            }
        }
        // Other variants carry no source location.
        other @ (radicle_nickel_eval::NickelError::Deserialization { .. }
        | radicle_nickel_eval::NickelError::Io { .. }
        | radicle_nickel_eval::NickelError::StdlibResolution { .. }
        | radicle_nickel_eval::NickelError::TemplateGeneration { .. }
        | radicle_nickel_eval::NickelError::Serialization { .. }
        | radicle_nickel_eval::NickelError::InvalidRequest { .. }) => other,
    };
    debug_assert_eq!(std::mem::discriminant(&mapped), variant, "only locations change");
    mapped
}

/// Map a wrapped position to the authored source, if it lies in it.
fn authored_position(wrapped: Position, lead_lines: u32) -> Option<Position> {
    let line_number = wrapped.line_number.checked_sub(lead_lines).filter(|line| *line > 0)?;
    let column_number = if line_number == 1 {
        wrapped.column_number.saturating_sub(1).max(1)
    } else {
        wrapped.column_number
    };
    Some(Position { line_number, column_number })
}

/// Snippet rows inside an authored-file block.
#[derive(Default)]
struct SnippetState {
    is_in_authored: bool,
    is_on_first_line: bool,
}

fn authored_message(message: &str, layout: &WrapperLayout<'_>) -> String {
    let header = format!("┌─ {}:", layout.label);
    let mut state = SnippetState::default();
    let mut lines = Vec::with_capacity(message.lines().count().saturating_add(1));
    for line in message.split('\n') {
        if let Some(at) = line.find(&header) {
            // `┌─ label:LINE:COL` opens a snippet of the authored file.
            let (prefix, rest) = line.split_at(at.saturating_add(header.len()));
            let relocated = parse_position(rest).and_then(|wrapped| authored_position(wrapped, layout.lead_lines));
            state.is_in_authored = relocated.is_some();
            lines.push(match relocated {
                Some(authored) => format!("{prefix}{}:{}", authored.line_number, authored.column_number),
                None => line.to_string(),
            });
            continue;
        }
        if line.contains("┌─ ") {
            state.is_in_authored = false;
        }
        lines.push(if state.is_in_authored { authored_row(line, layout.lead_lines, &mut state) } else { line.to_string() });
    }
    debug_assert_eq!(lines.len(), message.split('\n').count(), "rows are rewritten in place");
    let rewritten = lines.join("\n");
    debug_assert!(!state.is_in_authored || rewritten.contains(&header), "an authored block keeps its header");
    rewritten
}

fn parse_position(text: &str) -> Option<Position> {
    let mut parts = text.splitn(2, ':');
    let line_number = parts.next()?.parse().ok()?;
    let column_number = parts.next()?.parse().ok()?;
    Some(Position { line_number, column_number })
}

/// Renumber a `N │ text` row; on authored line 1, drop the wrapper's `(` and pull the
/// marker rows under it one column left.
fn authored_row(line: &str, lead_lines: u32, state: &mut SnippetState) -> String {
    let Some((gutter, text)) = line.split_once('│') else { return line.to_string() };
    let number = gutter.trim();
    if number.is_empty() {
        // A marker row (`│     ^`) belongs to the numbered row above it.
        let shifted = text.strip_prefix("  ").filter(|_| state.is_on_first_line);
        return shifted.map_or_else(|| line.to_string(), |rest| format!("{gutter}│ {rest}"));
    }
    let Some(authored_line) = number.parse::<u32>().ok().and_then(|wrapped| wrapped.checked_sub(lead_lines)).filter(|line| *line > 0)
    else {
        state.is_on_first_line = false;
        return line.to_string();
    };
    state.is_on_first_line = authored_line == 1;
    let width = gutter.len();
    let gutter = format!("{:>width$}", format!("{authored_line} "));
    debug_assert_eq!(gutter.len(), width.max(gutter.len()), "the gutter keeps its width");
    let text = if state.is_on_first_line { text.replacen(" (", " ", 1) } else { text.to_string() };
    // The authored source's last line carries the wrapper's closing tail.
    let text = text.find(WRAPPER_TAIL).map_or(text.as_str(), |at| &text[..at]).to_string();
    debug_assert!(!text.contains(WRAPPER_TAIL), "the wrapper tail is removed");
    format!("{gutter}│{text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evaluation(message: &str, wrapped: Position) -> radicle_nickel_eval::NickelError {
        radicle_nickel_eval::NickelError::Evaluation {
            message: message.to_string(),
            location: Some(radicle_nickel_eval::SourceLocation {
                file: Some("p.ncl".to_string()),
                line: wrapped.line_number,
                col: wrapped.column_number,
            }),
            diagnostic_context: None,
        }
    }

    fn mapped(message: &str, wrapped: Position) -> (String, Option<radicle_nickel_eval::SourceLocation>) {
        // A two-line contract puts the source on wrapped line 3.
        let layout = WrapperLayout { label: "p.ncl", lead_lines: lead_lines("{\n  T = Dyn }") };
        match authored_error(evaluation(message, wrapped), &layout) {
            radicle_nickel_eval::NickelError::Evaluation { message, location, .. } => (message, location),
            other => panic!("variant changed: {other:?}"),
        }
    }

    #[test]
    fn authored_locations_lose_the_wrapper_offset() {
        let at = |line_number, column_number| Position { line_number, column_number };
        let (message, location) = mapped(
            "error: unexpected token\n    ┌─ p.ncl:3:14\n    │\n  3 │ (not nickel {{\n    │              ^\n",
            at(3, 14),
        );
        assert_eq!(message, "error: unexpected token\n    ┌─ p.ncl:1:13\n    │\n  1 │ not nickel {{\n    │             ^\n");
        let location = location.expect("location kept");
        assert_eq!((location.line, location.col), (1, 13));
        // Later lines keep their column; another file's snippet is untouched.
        let (message, _) = mapped(
            "error: unbound identifier `y`\n  ┌─ p.ncl:7:3\n  │\n7 │   y\n  │   ^\n  ┌─ lib.ncl:9:1\n  │\n9 │ x\n",
            at(7, 3),
        );
        assert_eq!(message, "error: unbound identifier `y`\n  ┌─ p.ncl:5:3\n  │\n5 │   y\n  │   ^\n  ┌─ lib.ncl:9:1\n  │\n9 │ x\n");
        // The last source line loses the wrapper's tail.
        let (message, _) = mapped(
            "error: unbound identifier `y`\n  ┌─ p.ncl:3:15\n  │\n3 │ (let x = 1 in y) | __nickel_eval_contract__.T\n  │               ^\n",
            at(3, 15),
        );
        assert_eq!(message, "error: unbound identifier `y`\n  ┌─ p.ncl:1:14\n  │\n1 │ let x = 1 in y\n  │              ^\n");
        // A location inside the contract itself stays as reported.
        let (message, _) = mapped("error: x\n  ┌─ p.ncl:1:5\n", at(1, 5));
        assert_eq!(message, "error: x\n  ┌─ p.ncl:1:5\n");
    }
}
