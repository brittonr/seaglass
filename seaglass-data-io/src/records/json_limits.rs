//! Bounded JSON structural admission for tabular JSON reads (RT-2).
//!
//! The preflight is an iterative byte scanner over the source. It tracks
//! string, escape, object, and array state without recursion, so hostile
//! nesting is rejected with a typed diagnostic before polars recursion can
//! overflow the stack. Delimiters inside quoted strings are data, not
//! structure.

use polars::prelude::PolarsResult;

/// Default maximum JSON nesting depth admitted before polars recursion.
pub const DEFAULT_MAX_JSON_NESTING_DEPTH: u32 = 256;
/// Default maximum structural-token budget (every non-whitespace byte counts).
pub const DEFAULT_MAX_JSON_STRUCTURAL_TOKENS: u32 = 1_000_000;
/// Default maximum source bytes admitted for in-memory JSON reads.
const DEFAULT_MAX_JSON_SOURCE_MIB: u64 = 512;
const KIBIBYTES_PER_MEBIBYTE: u64 = 1_024;
const BYTES_PER_KIBIBYTE: u64 = 1_024;
pub const DEFAULT_MAX_JSON_SOURCE_BYTES: u64 = DEFAULT_MAX_JSON_SOURCE_MIB
    .saturating_mul(KIBIBYTES_PER_MEBIBYTE)
    .saturating_mul(BYTES_PER_KIBIBYTE);

/// Explicit JSON read limits; zero or inconsistent values fail validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonReadLimits {
    pub max_nesting_depth: u32,
    pub max_structural_tokens: u32,
    pub max_source_bytes: u64,
}

impl Default for JsonReadLimits {
    fn default() -> Self {
        Self {
            max_nesting_depth: DEFAULT_MAX_JSON_NESTING_DEPTH,
            max_structural_tokens: DEFAULT_MAX_JSON_STRUCTURAL_TOKENS,
            max_source_bytes: DEFAULT_MAX_JSON_SOURCE_BYTES,
        }
    }
}

impl JsonReadLimits {
    pub fn validate(&self) -> Result<(), String> {
        if self.max_nesting_depth == 0 {
            return Err("JSON max_nesting_depth must be greater than zero".to_string());
        }
        if self.max_structural_tokens == 0 {
            return Err("JSON max_structural_tokens must be greater than zero".to_string());
        }
        if self.max_source_bytes == 0 {
            return Err("JSON max_source_bytes must be greater than zero".to_string());
        }
        Ok(())
    }

    pub fn validate_source(&self, data: &[u8]) -> Result<(), String> {
        self.validate()?;
        let source_len = u64::try_from(data.len())
            .map_err(|_| "JSON source length did not fit u64".to_string())?;
        if source_len > self.max_source_bytes {
            return Err(format!(
                "JSON source is {source_len} bytes, above limit {}",
                self.max_source_bytes
            ));
        }
        Ok(())
    }

    /// Iterative structural preflight. Returns observed facts or a typed limit/
    /// syntax diagnostic. Never recurses.
    pub fn scan_structure(&self, data: &[u8]) -> Result<JsonStructureFacts, String> {
        self.validate_source(data)?;
        let mut depth: u32 = 0;
        let mut max_depth: u32 = 0;
        let mut tokens: u64 = 0;
        let mut is_in_string = false;
        let mut is_escaped = false;
        for byte in data {
            if is_in_string {
                if is_escaped {
                    is_escaped = false;
                } else if *byte == b'\\' {
                    is_escaped = true;
                } else if *byte == b'"' {
                    is_in_string = false;
                }
                continue;
            }
            match byte {
                b' ' | b'\t' | b'\r' | b'\n' => {}
                b'"' => is_in_string = true,
                b'[' | b'{' => {
                    depth = depth
                        .checked_add(1)
                        .ok_or_else(|| "JSON nesting depth overflow".to_string())?;
                    if depth > self.max_nesting_depth {
                        return Err(format!(
                            "JSON nesting depth is {depth}, limit is {}",
                            self.max_nesting_depth
                        ));
                    }
                    max_depth = max_depth.max(depth);
                }
                b']' | b'}' => {
                    if depth == 0 {
                        return Err("JSON has an unmatched closing bracket".to_string());
                    }
                    depth -= 1;
                }
                _ => {}
            }
            tokens = tokens
                .checked_add(1)
                .ok_or_else(|| "JSON structural token count overflow".to_string())?;
            if tokens > u64::from(self.max_structural_tokens) {
                return Err(format!(
                    "JSON structural token count is {tokens}, limit is {}",
                    self.max_structural_tokens
                ));
            }
        }
        if is_in_string {
            return Err("JSON string is unterminated".to_string());
        }
        if depth != 0 {
            return Err("JSON has unterminated brackets".to_string());
        }
        Ok(JsonStructureFacts {
            max_depth,
            token_count: tokens,
        })
    }
}

/// Observed structural facts from a bounded JSON preflight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonStructureFacts {
    pub max_depth: u32,
    pub token_count: u64,
}

/// Admit one JSON payload under the limits, mapping violations to a polars
/// error so the existing read signatures stay unchanged.
pub fn admit_json_read(data: &[u8], limits: &JsonReadLimits) -> PolarsResult<()> {
    limits.scan_structure(data).map(|_| ()).map_err(|message| {
        polars::prelude::PolarsError::ComputeError(format!("Failed to read JSON: {message}").into())
    })
}

#[cfg(test)]
mod redteam_tests {
    use super::*;

    fn limits() -> JsonReadLimits {
        JsonReadLimits {
            max_nesting_depth: 100,
            max_structural_tokens: 10_000,
            max_source_bytes: 1_000_000,
        }
    }

    #[test]
    fn scalar_array_admitted() {
        let data = b"[{\"a\": 1}, {\"a\": 2}]";
        let facts = limits()
            .scan_structure(data)
            .expect("in-budget json admitted");
        assert_eq!(facts.max_depth, 2);
        assert!(facts.token_count > 0);
    }

    #[test]
    fn escaped_quotes_inside_string_do_not_build_depth() {
        let data = br#"[{"a": "[\"{[{\"}]"}]"#;
        let facts = limits()
            .scan_structure(data)
            .expect("string delimiters are data");
        assert_eq!(facts.max_depth, 2);
    }

    #[test]
    fn over_depth_rejected_before_recursion() {
        let mut data = Vec::with_capacity(300);
        for i in 0..250 {
            data.push(b'[');
            data.push(b'{');
            let _ = i;
        }
        for _ in 0..250 {
            data.push(b'}');
            data.push(b']');
        }
        let error = limits()
            .scan_structure(&data)
            .expect_err("deep json must be rejected by the budget");
        assert!(error.contains("nesting depth is"));
    }

    #[test]
    fn unterminated_string_rejected() {
        let error = limits()
            .scan_structure(b"[{\"a\": \"unterminated}]")
            .expect_err("unterminated string must be rejected");
        assert!(error.contains("unterminated"));
    }

    #[test]
    fn unmatched_closer_rejected() {
        let error = limits()
            .scan_structure(b"[}]")
            .expect_err("unmatched closer must be rejected");
        assert!(error.contains("unmatched closing"));
    }

    #[test]
    fn source_byte_limit_rejected() {
        let small = JsonReadLimits {
            max_source_bytes: 3,
            ..limits()
        };
        let error = small
            .validate_source(b"[1,2,3]")
            .expect_err("oversized source must be rejected");
        assert!(error.contains("above limit"));
    }

    #[test]
    fn zero_limits_fail_validation() {
        let bad = JsonReadLimits {
            max_nesting_depth: 0,
            ..limits()
        };
        assert!(bad.validate().is_err());
        let bad_tokens = JsonReadLimits {
            max_structural_tokens: 0,
            ..limits()
        };
        assert!(bad_tokens.validate().is_err());
    }
}
