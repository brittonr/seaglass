//! Strict RFC 4648 base64 codec for bounded Arrow IPC and pipeline headers.

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BASE64_PAD: u8 = b'=';
const INVALID_BASE64_VALUE: u8 = 0xFF;

struct DecodedQuad {
    bytes: [u8; 3],
    len: usize,
}

/// Encode raw bytes as standard RFC 4648 base64.
pub fn encode_base64(bytes: &[u8]) -> String {
    let expected_len = bytes.len().div_ceil(3).saturating_mul(4);
    let mut out = String::with_capacity(expected_len);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let i0 = usize::from(b0 >> 2);
        let i1 = usize::from(((b0 & 0x03) << 4) | (b1 >> 4));
        let i2 = usize::from(((b1 & 0x0F) << 2) | (b2 >> 6));
        let i3 = usize::from(b2 & 0x3F);
        out.push(char::from(BASE64_ALPHABET[i0]));
        out.push(char::from(BASE64_ALPHABET[i1]));
        out.push(if chunk.len() > 1 {
            char::from(BASE64_ALPHABET[i2])
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            char::from(BASE64_ALPHABET[i3])
        } else {
            '='
        });
    }
    debug_assert_eq!(out.len(), expected_len);
    debug_assert_eq!(out.len() % 4, 0);
    out
}

/// Strictly decode standard RFC 4648 base64 into bounded bytes.
pub fn decode_base64_strict(
    input: &str,
    max_decoded_bytes: u32,
) -> Result<Vec<u8>, super::codec::PayloadError> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.len() % 4 != 0 {
        return Err(super::codec::PayloadError::InvalidInput {
            reason: "base64 payload must be non-empty and a multiple of 4 bytes".to_string(),
        });
    }
    let max_limit_bytes = super::codec::u32_to_usize(max_decoded_bytes);
    let raw = trimmed.as_bytes();
    let max_out = (raw.len() / 4).saturating_mul(3);
    if max_out > max_limit_bytes.saturating_add(2) {
        return Err(super::codec::PayloadError::BodyTooLarge {
            actual_bytes: max_out,
            max_bytes: max_limit_bytes,
        });
    }
    let mut out = Vec::with_capacity(max_out);
    for (idx, quad) in raw.as_chunks::<4>().0.iter().enumerate() {
        let is_last = idx.saturating_add(1).saturating_mul(4) == raw.len();
        let decoded = decode_base64_quad(quad, is_last)?;
        out.extend_from_slice(&decoded.bytes[..decoded.len]);
    }
    super::codec::validate_byte_bound(super::codec::ByteBound {
        actual_bytes: out.len(),
        max_bytes: max_decoded_bytes,
    })?;
    debug_assert!(out.len() <= max_limit_bytes);
    Ok(out)
}

fn decode_base64_quad(
    quad: &[u8],
    is_last: bool,
) -> Result<DecodedQuad, super::codec::PayloadError> {
    debug_assert_eq!(quad.len(), 4);
    let v0 = decode_base64_char(quad[0])?;
    let v1 = decode_base64_char(quad[1])?;
    debug_assert!(v0 < 64 && v1 < 64);
    if quad[2] == BASE64_PAD {
        if !is_last || quad[3] != BASE64_PAD {
            return Err(invalid_base64_error());
        }
        return Ok(DecodedQuad {
            bytes: [(v0 << 2) | (v1 >> 4), 0, 0],
            len: 1,
        });
    }
    let v2 = decode_base64_char(quad[2])?;
    if quad[3] == BASE64_PAD {
        if !is_last {
            return Err(invalid_base64_error());
        }
        return Ok(DecodedQuad {
            bytes: [(v0 << 2) | (v1 >> 4), (v1 << 4) | (v2 >> 2), 0],
            len: 2,
        });
    }
    let v3 = decode_base64_char(quad[3])?;
    Ok(DecodedQuad {
        bytes: [(v0 << 2) | (v1 >> 4), (v1 << 4) | (v2 >> 2), (v2 << 6) | v3],
        len: 3,
    })
}

const fn decode_base64_byte(byte: u8) -> u8 {
    match byte {
        b'A'..=b'Z' => byte.wrapping_sub(b'A'),
        b'a'..=b'z' => byte.wrapping_sub(b'a').wrapping_add(26),
        b'0'..=b'9' => byte.wrapping_sub(b'0').wrapping_add(52),
        b'+' => 62,
        b'/' => 63,
        _ => INVALID_BASE64_VALUE,
    }
}

pub(crate) fn decode_base64_char(byte: u8) -> Result<u8, super::codec::PayloadError> {
    let value = decode_base64_byte(byte);
    if value == INVALID_BASE64_VALUE {
        return Err(invalid_base64_error());
    }
    Ok(value)
}

fn invalid_base64_error() -> super::codec::PayloadError {
    super::codec::PayloadError::InvalidInput {
        reason: "invalid RFC 4648 base64 encoding".to_string(),
    }
}
