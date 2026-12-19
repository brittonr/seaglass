/// Screen labels and diagnostics without treating ordinary `Basic` prose as
/// HTTP credentials. Endpoint requests use the stricter value scanner instead.
/// Assignments, URI userinfo, and Bearer values retain conservative screening.
pub fn free_text_contains_inline_credentials(text: &str) -> bool {
    contains_sensitive_assignment(text)
        || contains_uri_userinfo(text.as_bytes())
        || contains_free_text_authorization(text.as_bytes())
}

fn contains_free_text_authorization(bytes: &[u8]) -> bool {
    for (index, _) in bytes.iter().enumerate() {
        if index
            .checked_sub(1)
            .and_then(|previous| bytes.get(previous))
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        {
            continue;
        }
        let remaining = &bytes[index..];
        if remaining
            .get(..6)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"bearer"))
            && remaining.get(6).is_some_and(u8::is_ascii_whitespace)
        {
            return true;
        }
        if !remaining
            .get(..5)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"basic"))
            || !remaining.get(5).is_some_and(u8::is_ascii_whitespace)
        {
            continue;
        }
        let Some(token) = remaining.get(5..).and_then(|suffix| {
            suffix
                .split(|byte| !byte.is_ascii_alphanumeric() && !matches!(byte, b'+' | b'/' | b'='))
                .find(|part| !part.is_empty())
        }) else {
            continue;
        };
        if basic_token_contains_user_password(token) {
            return true;
        }
    }
    false
}

fn basic_token_contains_user_password(token: &[u8]) -> bool {
    let (quartets, remainder) = token.as_chunks::<4>();
    if token.is_empty() || !remainder.is_empty() {
        return false;
    }
    let mut has_separator = false;
    for (index, quartet) in quartets.iter().enumerate() {
        let is_last = index.saturating_add(1) == quartets.len();
        let [first, second, third, fourth] = *quartet;
        let (Some(first), Some(second)) = (base64_digit(first), base64_digit(second)) else {
            return false;
        };
        has_separator |= (first.wrapping_shl(2) | (second >> 4)) == b':';
        if third == b'=' {
            return is_last && fourth == b'=' && has_separator;
        }
        let Some(third) = base64_digit(third) else {
            return false;
        };
        has_separator |= (second.wrapping_shl(4) | (third >> 2)) == b':';
        if fourth == b'=' {
            return is_last && has_separator;
        }
        let Some(fourth) = base64_digit(fourth) else {
            return false;
        };
        has_separator |= (third.wrapping_shl(6) | fourth) == b':';
    }
    has_separator
}

const fn base64_digit(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => byte.checked_sub(b'A'),
        b'a'..=b'z' => match byte.checked_sub(b'a') {
            Some(offset) => offset.checked_add(26),
            None => None,
        },
        b'0'..=b'9' => match byte.checked_sub(b'0') {
            Some(offset) => offset.checked_add(52),
            None => None,
        },
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}
#[cfg(test)]
mod prose_tests {
    include!("prose/tests.rs");
}
