const fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => byte.checked_sub(b'0'),
        b'a'..=b'f' | b'A'..=b'F' => (byte & 0x0f).checked_add(9),
        _ => None,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "iterator traversal and closures are not const APIs"
    )
)]
fn contains_percent_decoded_part(bytes: &[u8], part: &[u8]) -> bool {
    bytes.iter().enumerate().any(|(start, _)| {
        let mut offset = start;
        part.iter().all(|expected| {
            let Some(remaining) = bytes.get(offset..) else {
                return false;
            };
            let (actual, width) = match remaining {
                [b'%', high, low, ..] => {
                    let (Some(high), Some(low)) = (hex_digit(*high), hex_digit(*low)) else {
                        return false;
                    };
                    ((high << 4) | low, 3)
                }
                [byte, ..] => (*byte, 1),
                [] => return false,
            };
            let Some(next) = offset.checked_add(width) else {
                return false;
            };
            offset = next;
            actual.eq_ignore_ascii_case(expected)
        })
    })
}

fn sensitive_reference_key(mut key: &str) -> bool {
    let mut has_ref = false;
    while key
        .as_bytes()
        .get(key.len().saturating_sub(4)..)
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case(b"_ref"))
    {
        has_ref = true;
        key = key.get(..key.len().saturating_sub(4)).unwrap_or_default();
    }
    has_ref && ProviderEndpointSpec::param_is_sensitive(key)
}

fn parameter_key_or_reference_is_sensitive(parameter: ProviderParameterRef<'_>) -> bool {
    ProviderEndpointSpec::param_is_sensitive(parameter.key)
        || (sensitive_reference_key(parameter.key)
            && parameter
                .value
                .strip_prefix("cred://")
                .is_none_or(|reference| reference.trim().is_empty()))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "string pattern matching and iterator closures are not const APIs"
    )
)]
fn contains_sensitive_assignment(value: &str) -> bool {
    value.match_indices(['=', ':']).any(|(index, _)| {
        let key = value[..index]
            .trim_end()
            .trim_end_matches(['\'', '"', '`'])
            .rsplit(|character: char| {
                !character.is_ascii_alphanumeric() && !matches!(character, '_' | '-' | '.' | '%')
            })
            .next()
            .unwrap_or_default();
        let Some(start) = index.checked_add(1) else {
            return true;
        };
        parameter_key_or_reference_is_sensitive(ProviderParameterRef {
            key,
            value: value[start..]
                .trim_start()
                .trim_start_matches(['\'', '"', '`']),
        })
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "iterator traversal and closures are not const APIs"
    )
)]
fn contains_http_authorization(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.iter().enumerate().any(|(index, _)| {
        if index
            .checked_sub(1)
            .and_then(|previous| bytes.get(previous))
            .is_some_and(|previous| previous.is_ascii_alphanumeric() || *previous == b'_')
        {
            return false;
        }
        let remaining = &bytes[index..];
        [b"bearer".as_slice(), b"basic"].iter().any(|scheme| {
            remaining
                .get(..scheme.len())
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(scheme))
                && remaining
                    .get(scheme.len())
                    .is_some_and(u8::is_ascii_whitespace)
        })
    })
}

// Return a decoded URI byte and the checked position immediately after it.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked slice access and Option combinators are not const APIs"
    )
)]
fn uri_byte(bytes: &[u8], index: usize) -> Option<(u8, usize)> {
    let remaining = bytes.get(index..)?;
    let (byte, width) = match remaining {
        [b'%', high, low, ..] => match (hex_digit(*high), hex_digit(*low)) {
            (Some(high), Some(low)) => ((high << 4) | low, 3),
            _ => (b'%', 1),
        },
        [byte, ..] => (*byte, 1),
        [] => return None,
    };
    Some((byte, index.checked_add(width)?))
}

fn uri_authority_contains_userinfo(bytes: &[u8], slash: usize) -> bool {
    let Some((b'/', second)) = uri_byte(bytes, slash) else {
        return false;
    };
    let Some((b'/', mut authority)) = uri_byte(bytes, second) else {
        return false;
    };
    while authority < bytes.len() {
        let Some((byte, next)) = uri_byte(bytes, authority) else {
            return true;
        };
        if matches!(byte, b'/' | b'?' | b'#') {
            return false;
        }
        if byte == b'@' {
            return true;
        }
        authority = next;
    }
    false
}

// Scan one percent-decoding layer without allocating embedded query values or
// treating ordinary email addresses as URI userinfo.
fn contains_uri_userinfo(bytes: &[u8]) -> bool {
    let mut index = 0;
    let mut scheme_start = 0;
    while index < bytes.len() {
        let Some((byte, next)) = uri_byte(bytes, index) else {
            return true;
        };
        let has_scheme_prefix = byte == b':'
            && scheme_start < index
            && uri_byte(bytes, scheme_start).is_some_and(|(first, _)| first.is_ascii_alphabetic());
        if has_scheme_prefix && uri_authority_contains_userinfo(bytes, next) {
            return true;
        }
        if !byte.is_ascii_alphanumeric() && !matches!(byte, b'+' | b'-' | b'.') {
            scheme_start = next;
        }
        index = next;
    }
    false
}
