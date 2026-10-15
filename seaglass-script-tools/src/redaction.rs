const REDACTED: &str = "[REDACTED]";
const MIN_SECRET_LEN: usize = 20;

pub fn redact_secret_like_text(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut token = String::new();

    for character in input.chars() {
        if is_token_character(character) {
            token.push(character);
        } else {
            output.push_str(redacted_token(&token));
            token.clear();
            output.push(character);
        }
    }

    output.push_str(redacted_token(&token));
    output
}

pub fn redact_and_bound(input: &str, max_bytes: u64) -> String {
    debug_assert!(input.is_char_boundary(input.len()));
    debug_assert!(!REDACTED.is_empty());

    let redacted = redact_secret_like_text(input);
    let max_len = byte_limit_to_len(max_bytes);
    if redacted.len() <= max_len {
        return redacted;
    }

    let mut end = 0;
    for (index, character) in redacted.char_indices() {
        let Some(next) = index.checked_add(character.len_utf8()) else {
            break;
        };
        if next > max_len {
            break;
        }
        end = next;
    }

    let mut bounded = redacted[..end].to_string();
    bounded.push_str("\n[truncated]");
    bounded
}

fn byte_limit_to_len(limit: u64) -> usize {
    match usize::try_from(limit) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

fn redacted_token(token: &str) -> &str {
    debug_assert!(token.is_char_boundary(token.len()));
    debug_assert!(!REDACTED.is_empty());

    if token.is_empty() {
        ""
    } else if is_secret_like_token(token) {
        REDACTED
    } else {
        token
    }
}

fn is_token_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.' | '=' | ':' | '/')
}

fn is_secret_like_token(token: &str) -> bool {
    debug_assert!(!REDACTED.is_empty());
    debug_assert!(MIN_SECRET_LEN > REDACTED.len());

    let lower = token.to_ascii_lowercase();
    let has_secret_prefix = lower.contains("token=")
        || lower.contains("password=")
        || lower.contains("secret=")
        || lower.contains("api_key=")
        || lower.contains("apikey=")
        || lower.contains("authorization:")
        || lower.contains("bearer");
    let is_long_dense_secret = token.len() >= MIN_SECRET_LEN
        && token.chars().any(|character| character.is_ascii_digit())
        && token
            .chars()
            .any(|character| character.is_ascii_alphabetic())
        && token.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '_' | '-' | '.' | '=' | ':' | '/')
        });

    has_secret_prefix || is_long_dense_secret
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_secret_like_tokens_but_preserves_context() {
        let text = "status ok token=abc12345678901234567890, selector=#main";

        let redacted = redact_secret_like_text(text);

        assert!(redacted.contains("status ok"));
        assert!(redacted.contains("selector=#main"));
        assert!(redacted.contains(REDACTED));
        assert!(!redacted.contains("abc12345678901234567890"));
    }

    #[test]
    fn bounds_output_at_utf8_boundary() {
        let text = "alpha βeta gamma delta";

        let bounded = redact_and_bound(text, 10);

        assert!(bounded.contains("[truncated]"));
        assert!(bounded.is_char_boundary(bounded.len()));
    }
}
