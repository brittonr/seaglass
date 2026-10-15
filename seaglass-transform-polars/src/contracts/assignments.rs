struct AssignmentScan {
    start: usize,
    depth: u32,
    is_in_string: bool,
    is_escaped: bool,
}

impl AssignmentScan {
    const fn new() -> Self {
        Self {
            start: 0,
            depth: 0,
            is_in_string: false,
            is_escaped: false,
        }
    }

    const fn consume_string_character(&mut self, character: char) -> bool {
        if !self.is_in_string {
            return false;
        }
        if self.is_escaped {
            self.is_escaped = false;
        } else if character == '\\' {
            self.is_escaped = true;
        } else if character == '"' {
            self.is_in_string = false;
        }
        true
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "fallible parsing preserves structured rejection behavior; assertions would turn invalid input into panics"
    )
)]
fn split_top_level_assignments(input: &str) -> Result<Vec<String>, DataParamContractError> {
    let assignment_slots = input
        .bytes()
        .filter(|byte| *byte == b',')
        .count()
        .saturating_add(1);
    let mut assignments = Vec::with_capacity(assignment_slots);
    let mut state = AssignmentScan::new();
    for (index, character) in input.char_indices() {
        if state.consume_string_character(character) {
            continue;
        }
        match character {
            '"' => state.is_in_string = true,
            '[' | '{' => state.depth = state.depth.saturating_add(1),
            ']' | '}' if state.depth == 0 => {
                return Err(invalid("params", UNBALANCED_DELIMITER_REASON.to_string()));
            }
            ']' | '}' => state.depth = state.depth.saturating_sub(1),
            ',' if state.depth == 0 => {
                assignments.push(parse_assignment(input, state.start..index)?);
                state.start = index.saturating_add(character.len_utf8());
            }
            _ => {}
        }
    }
    validate_finished_scan(&state)?;
    assignments.push(parse_assignment(input, state.start..input.len())?);
    Ok(assignments)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn validate_finished_scan(state: &AssignmentScan) -> Result<(), DataParamContractError> {
    if state.is_in_string {
        return Err(invalid("params", UNTERMINATED_STRING_REASON.to_string()));
    }
    if state.depth != 0 {
        return Err(invalid("params", UNBALANCED_DELIMITER_REASON.to_string()));
    }
    Ok(())
}

fn parse_assignment(
    input: &str,
    range: std::ops::Range<usize>,
) -> Result<String, DataParamContractError> {
    let assignment = input[range].trim();
    if assignment.is_empty() {
        return Err(invalid("params", EMPTY_ASSIGNMENT_REASON.to_string()));
    }
    Ok(assignment.to_string())
}

fn insert_assignment(
    params: &mut std::collections::HashMap<String, String>,
    assignment: &str,
) -> Result<(), DataParamContractError> {
    let Some((key, value)) = assignment.split_once('=') else {
        return Err(invalid("params", MALFORMED_ASSIGNMENT_REASON.to_string()));
    };
    let key = key.trim();
    if key.is_empty() {
        return Err(invalid("params", EMPTY_KEY_REASON.to_string()));
    }
    params.insert(key.to_string(), value.trim().to_string());
    Ok(())
}
