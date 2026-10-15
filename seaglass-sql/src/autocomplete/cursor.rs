//! Cursor byte-index helpers for autocomplete.

const MAX_UTF8_CODEPOINT_BYTES: usize = 4;

/// Convert a user cursor position to a safe byte index in `input`.
pub(super) fn byte_index(input: &str, cursor_pos: u32) -> usize {
    let requested_index = match usize::try_from(cursor_pos) {
        Ok(index) => index,
        Err(_) => input.len(),
    };
    let bounded_index = requested_index.min(input.len());
    previous_char_boundary(input, bounded_index)
}

fn previous_char_boundary(input: &str, index: usize) -> usize {
    let mut candidate = index;
    for _ in 0..MAX_UTF8_CODEPOINT_BYTES {
        if input.is_char_boundary(candidate) {
            return candidate;
        }
        candidate = candidate.saturating_sub(1);
    }
    debug_assert!(input.is_char_boundary(candidate));
    candidate
}

#[cfg(test)]
mod tests {
    const ASCII_CURSOR: u32 = 3;
    const EXPECTED_ASCII_INDEX: usize = 3;
    const MULTIBYTE_MIDDLE_CURSOR: u32 = 1;
    const OVERFLOW_CURSOR: u32 = u32::MAX;
    const ASCII_INPUT: &str = "abcdef";
    const MULTIBYTE_INPUT: &str = "éclair";

    #[test]
    fn byte_index_accepts_ascii_boundary() {
        assert_eq!(
            super::byte_index(ASCII_INPUT, ASCII_CURSOR),
            EXPECTED_ASCII_INDEX
        );
    }

    #[test]
    fn byte_index_clamps_overflow_to_input_len() {
        assert_eq!(
            super::byte_index(ASCII_INPUT, OVERFLOW_CURSOR),
            ASCII_INPUT.len()
        );
    }

    #[test]
    fn byte_index_backs_up_from_invalid_utf8_boundary() {
        assert_eq!(
            super::byte_index(MULTIBYTE_INPUT, MULTIBYTE_MIDDLE_CURSOR),
            0
        );
    }
}
