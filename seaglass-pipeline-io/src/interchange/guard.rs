#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the rejection path allocates a structured diagnostic with the observed and configured byte counts"
    )
)]
fn validate_pipeline_payload_bytes(
    bytes: &[u8],
    limits: PipelineDeserializeLimits,
) -> Result<(), PipelineFormatError> {
    if bytes.len() > limits.max_payload_bytes {
        return Err(PipelineFormatError::DataLoading(format!(
            "Pipeline document payload is {} bytes, limit is {} bytes",
            bytes.len(),
            limits.max_payload_bytes
        )));
    }

    Ok(())
}

fn validate_pipeline_text_complexity(
    text: &str,
    limits: PipelineDeserializeLimits,
) -> Result<(), PipelineFormatError> {
    debug_assert!(limits.max_text_nesting > 0);
    debug_assert!(limits.max_text_structural_tokens > 0);
    let mut depth = 0_usize;
    let mut max_depth = 0_usize;
    let mut structural_tokens = 0_usize;
    let mut is_escaped = false;
    let mut is_in_string = false;

    for ch in text.chars() {
        if consume_string_char(ch, &mut is_in_string, &mut is_escaped) {
            continue;
        }

        match ch {
            '"' => is_in_string = true,
            '{' | '[' | '(' => {
                structural_tokens = structural_tokens.saturating_add(1);
                depth = depth.saturating_add(1);
                max_depth = max_depth.max(depth);
            }
            '}' | ']' | ')' => {
                structural_tokens = structural_tokens.saturating_add(1);
                depth = depth.saturating_sub(1);
            }
            ':' | ',' => structural_tokens = structural_tokens.saturating_add(1),
            _ => {}
        }
    }

    if max_depth > limits.max_text_nesting {
        return Err(PipelineFormatError::DataLoading(format!(
            "Pipeline document nesting depth is {max_depth}, limit is {}",
            limits.max_text_nesting
        )));
    }

    if structural_tokens > limits.max_text_structural_tokens {
        return Err(PipelineFormatError::DataLoading(format!(
            "Pipeline document structural token count is {structural_tokens}, limit is {}",
            limits.max_text_structural_tokens
        )));
    }

    Ok(())
}

const fn consume_string_char(ch: char, is_in_string: &mut bool, is_escaped: &mut bool) -> bool {
    if !*is_in_string {
        return false;
    }
    if *is_escaped {
        *is_escaped = false;
        return true;
    }
    match ch {
        '\\' => *is_escaped = true,
        '"' => *is_in_string = false,
        _ => {}
    }
    true
}
