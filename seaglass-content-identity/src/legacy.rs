const LENGTH_PREFIX_SEPARATOR: &[u8] = b":";
const DECIMAL_DIGIT_COUNT: u8 = 10;
const HEX_NIBBLE_BITS: u8 = 4;

/// Derive the legacy `u64` compatibility hint from a full-width hex digest.
pub fn legacy_u64_from_digest_hex(digest_hex: &str) -> Result<u64, crate::LegacyDigestError> {
    let digest = digest_hex.as_bytes();
    if digest.len() < crate::LEGACY_U64_HEX_CHARS {
        return Err(crate::LegacyDigestError::DigestTooShort {
            actual_hex_chars: digest.len(),
        });
    }

    let mut bytes = [0_u8; crate::LEGACY_U64_BYTES];
    for (byte_index, byte) in bytes.iter_mut().enumerate() {
        let hex_index = byte_index.saturating_mul(crate::HEX_CHARS_PER_BYTE);
        let low_index = hex_index.saturating_add(1);
        debug_assert!(hex_index < digest.len());
        debug_assert!(low_index < digest.len());
        let high = hex_nibble(digest[hex_index])?;
        let low = hex_nibble(digest[low_index])?;
        *byte = (high << HEX_NIBBLE_BITS) | low;
    }
    Ok(u64::from_be_bytes(bytes))
}

/// Derive the legacy `u64` compatibility hint from content digest metadata.
pub fn legacy_u64_from_digest(
    digest: &crate::DomainSeparatedFingerprint,
) -> Result<u64, crate::LegacyDigestError> {
    legacy_u64_from_digest_hex(&digest.digest)
}

pub(crate) fn material_capacity(identity: &[u8], canonical_bytes: &[u8]) -> usize {
    decimal_len(identity.len())
        .saturating_add(LENGTH_PREFIX_SEPARATOR.len())
        .saturating_add(identity.len())
        .saturating_add(decimal_len(canonical_bytes.len()))
        .saturating_add(LENGTH_PREFIX_SEPARATOR.len())
        .saturating_add(canonical_bytes.len())
}

pub(crate) fn append_length_prefixed(output: &mut impl Extend<u8>, bytes: &[u8]) {
    output.extend(bytes.len().to_string().bytes());
    output.extend(LENGTH_PREFIX_SEPARATOR.iter().copied());
    output.extend(bytes.iter().copied());
}

fn decimal_len(value: usize) -> usize {
    value.to_string().len()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "invalid-byte diagnostics use the stable non-const char From implementation"
    )
)]
fn hex_nibble(byte: u8) -> Result<u8, crate::LegacyDigestError> {
    match byte {
        b'0'..=b'9' => Ok(byte.saturating_sub(b'0')),
        b'a'..=b'f' => Ok(byte
            .saturating_sub(b'a')
            .saturating_add(DECIMAL_DIGIT_COUNT)),
        b'A'..=b'F' => Ok(byte
            .saturating_sub(b'A')
            .saturating_add(DECIMAL_DIGIT_COUNT)),
        other => Err(crate::LegacyDigestError::InvalidHex {
            character: char::from(other),
        }),
    }
}
