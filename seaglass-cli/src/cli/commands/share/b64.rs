//! Strict bounded RFC 4648 standard Base64 encoder and decoder for share tickets.

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Maximum encoded share ticket payload size accepted (64 KiB).
pub const MAX_DECODED_BYTES: u32 = 65_536;

/// Functional core: encode raw bytes into RFC 4648 standard Base64 with `=` padding.
pub fn encode_standard(input: &[u8]) -> String {
    let expected_len = input.len().div_ceil(3).saturating_mul(4);
    let mut out = String::with_capacity(expected_len);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let i0 = usize::from(b0 >> 2);
        let i1 = usize::from(((b0 & 0x03) << 4) | (b1 >> 4));
        let i2 = usize::from(((b1 & 0x0f) << 2) | (b2 >> 6));
        let i3 = usize::from(b2 & 0x3f);
        out.push(char::from(ALPHABET[i0]));
        out.push(char::from(ALPHABET[i1]));
        out.push(if chunk.len() > 1 {
            char::from(ALPHABET[i2])
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            char::from(ALPHABET[i3])
        } else {
            '='
        });
    }
    debug_assert_eq!(out.len(), expected_len);
    debug_assert_eq!(out.len() % 4, 0);
    out
}

/// Functional core: decode strict RFC 4648 standard Base64 within `max_decoded_bytes`.
pub fn decode_strict(encoded: &str, max_decoded_bytes: u32) -> Result<Vec<u8>, String> {
    debug_assert!(max_decoded_bytes > 0);
    let max_limit_bytes = usize::try_from(max_decoded_bytes)
        .map_err(|_| "max_decoded_bytes exceeds platform usize".to_string())?;
    let bytes = encoded.as_bytes();
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return Err("base64 payload must be non-empty with length divisible by 4".to_string());
    }
    let estimated_max_bytes = (bytes.len() / 4).saturating_mul(3);
    if estimated_max_bytes > max_limit_bytes.saturating_add(2) {
        return Err(format!(
            "base64 payload exceeds maximum size of {max_decoded_bytes} bytes"
        ));
    }
    let mut decoded = Vec::with_capacity(estimated_max_bytes);
    let (chunks, remainder) = bytes.as_chunks::<4>();
    debug_assert_eq!(remainder.len(), 0);
    let chunk_count = chunks.len();
    for (idx, chunk) in chunks.iter().enumerate() {
        let is_last = idx.saturating_add(1) == chunk_count;
        let (buf, len) = decode_quad(chunk, is_last)?;
        decoded.extend_from_slice(&buf[..usize::from(len)]);
    }
    if decoded.len() > max_limit_bytes {
        return Err(format!(
            "decoded base64 payload exceeds maximum size of {max_decoded_bytes} bytes"
        ));
    }
    Ok(decoded)
}

const fn decode_quad(quad: &[u8; 4], is_last: bool) -> Result<([u8; 3], u8), &'static str> {
    let (Ok(a), Ok(b)) = (decode_sextet(quad[0]), decode_sextet(quad[1])) else {
        return Err("invalid base64 character in ticket");
    };
    if quad[2] == b'=' {
        return decode_double_pad([a, b], quad[3], is_last);
    }
    let Ok(c) = decode_sextet(quad[2]) else {
        return Err("invalid base64 character in ticket");
    };
    if quad[3] == b'=' {
        return decode_single_pad([a, b, c], is_last);
    }
    let Ok(d) = decode_sextet(quad[3]) else {
        return Err("invalid base64 character in ticket");
    };
    Ok(([(a << 2) | (b >> 4), (b << 4) | (c >> 2), (c << 6) | d], 3))
}

const fn decode_double_pad(
    pair: [u8; 2],
    fourth_byte: u8,
    is_last: bool,
) -> Result<([u8; 3], u8), &'static str> {
    if !is_last || fourth_byte != b'=' {
        return Err("invalid base64 padding position");
    }
    if (pair[1] & 0x0f) != 0 {
        return Err("non-canonical trailing base64 bits");
    }
    Ok(([(pair[0] << 2) | (pair[1] >> 4), 0, 0], 1))
}

const fn decode_single_pad(triple: [u8; 3], is_last: bool) -> Result<([u8; 3], u8), &'static str> {
    if !is_last {
        return Err("invalid base64 padding before final quantum");
    }
    if (triple[2] & 0x03) != 0 {
        return Err("non-canonical trailing base64 bits");
    }
    Ok((
        [
            (triple[0] << 2) | (triple[1] >> 4),
            (triple[1] << 4) | (triple[2] >> 2),
            0,
        ],
        2,
    ))
}

const fn decode_sextet(byte: u8) -> Result<u8, &'static str> {
    match byte {
        b'A'..=b'Z' => Ok(byte.saturating_sub(b'A')),
        b'a'..=b'z' => Ok(byte.saturating_sub(b'a').saturating_add(26)),
        b'0'..=b'9' => Ok(byte.saturating_sub(b'0').saturating_add(52)),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err("invalid base64 character in ticket"),
    }
}
