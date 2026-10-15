//! Bounded, iterative admission for authored Nickel source.

/// Default maximum Nickel source nesting depth admitted before evaluation.
pub const DEFAULT_MAX_NICKEL_SOURCE_DEPTH: u32 = 256;
const BLOCK_COMMENT_DELIMITER_BYTES: usize = 2;

/// Iterative Nickel source-depth admission. Never recurses.
pub fn validate_nickel_source_depth(source: &str) -> Result<(), seaglass_nickel_eval::NickelError> {
    debug_assert!(DEFAULT_MAX_NICKEL_SOURCE_DEPTH > 0);
    let bytes = source.as_bytes();
    let mut depth: u32 = 0;
    let mut is_in_string = false;
    let mut is_escaped = false;
    let mut is_line_comment = false;
    let mut block_comment_depth: u32 = 0;
    let mut index = 0_usize;

    while index < bytes.len() {
        debug_assert!(index < bytes.len());
        let byte = bytes[index];
        if is_in_string {
            update_string_state(byte, &mut is_in_string, &mut is_escaped);
            index = index.saturating_add(1);
            continue;
        }
        if is_line_comment {
            is_line_comment = byte != b'\n';
            index = index.saturating_add(1);
            continue;
        }
        if block_comment_depth > 0 {
            let is_comment_closing = byte == b'*' && next_byte_is(bytes, index, b'/');
            block_comment_depth = if is_comment_closing {
                block_comment_depth.saturating_sub(1)
            } else {
                block_comment_depth
            };
            index = index.saturating_add(if is_comment_closing {
                BLOCK_COMMENT_DELIMITER_BYTES
            } else {
                1
            });
            continue;
        }
        if byte == b'/' && next_byte_is(bytes, index, b'*') {
            block_comment_depth = 1;
            index = index.saturating_add(BLOCK_COMMENT_DELIMITER_BYTES);
            continue;
        }

        match byte {
            b'"' => is_in_string = true,
            b'#' => is_line_comment = true,
            b'[' | b'{' | b'(' => {
                depth = depth
                    .checked_add(1)
                    .ok_or_else(|| nickel_source_error("Nickel nesting depth overflow"))?;
                if depth > DEFAULT_MAX_NICKEL_SOURCE_DEPTH {
                    return Err(nickel_source_error(&format!(
                        "Nickel source nesting depth is {depth}, limit is {DEFAULT_MAX_NICKEL_SOURCE_DEPTH}"
                    )));
                }
            }
            b']' | b'}' | b')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        debug_assert!(depth <= DEFAULT_MAX_NICKEL_SOURCE_DEPTH);
        index = index.saturating_add(1);
        debug_assert!(index <= bytes.len());
    }
    debug_assert!(index >= bytes.len());
    Ok(())
}

const fn update_string_state(byte: u8, is_in_string: &mut bool, is_escaped: &mut bool) {
    if *is_escaped {
        *is_escaped = false;
        return;
    }
    if byte == b'\\' {
        *is_escaped = true;
        return;
    }
    if byte == b'"' {
        *is_in_string = false;
    }
}

const fn next_byte_is(bytes: &[u8], index: usize, expected: u8) -> bool {
    let Some(next_index) = index.checked_add(1) else {
        return false;
    };
    if next_index >= bytes.len() {
        return false;
    }
    bytes[next_index] == expected
}

fn nickel_source_error(message: &str) -> seaglass_nickel_eval::NickelError {
    seaglass_nickel_eval::NickelError::Evaluation {
        message: message.to_string(),
        location: None,
        diagnostic_context: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NICKEL_DEPTH_OVERAGE: u32 = 10;

    #[test]
    fn typical_pipeline_admitted() {
        let source = r#"{ io = { input_files = ["a.csv"], input_format = "csv", output_file = "o.csv", output_format = "csv" }, metadata = { description = "ok" }, pipeline = [], version = "0.1.0" }"#;
        validate_nickel_source_depth(source).expect("typical pipeline admitted");
    }

    #[test]
    fn deep_payload_rejected_before_evaluation() {
        let rejected_depth = DEFAULT_MAX_NICKEL_SOURCE_DEPTH
            .checked_add(NICKEL_DEPTH_OVERAGE)
            .expect("test depth must fit u32");
        let mut source = String::from("{");
        for _ in 0..rejected_depth {
            source.push('[');
        }
        source.push('1');
        for _ in 0..rejected_depth {
            source.push(']');
        }
        source.push('}');

        let error = validate_nickel_source_depth(&source)
            .expect_err("deep nickel must be rejected by the budget");

        assert!(error.to_string().contains("nesting depth is"));
    }

    #[test]
    fn brackets_inside_strings_are_data() {
        let source = "{ description = \"[[[\" }";
        validate_nickel_source_depth(source).expect("string delimiters are not structure");
    }

    #[test]
    fn comments_do_not_count_toward_depth() {
        let commented = "#[ not depth\n { ok = 1 }";
        validate_nickel_source_depth(commented).expect("line comment ignored");
        let block = "/* [[[[ */ { ok = 1 }";
        validate_nickel_source_depth(block).expect("block comment ignored");
    }
}
