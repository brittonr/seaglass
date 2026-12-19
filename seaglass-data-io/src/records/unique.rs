//! Reject duplicate JSON object keys without converting numeric tokens to `f64`.
//! The caller validates complete JSON syntax when it parses the raw document.

use std::borrow::Cow;
use std::collections::BTreeSet;
use polars::prelude::{PolarsError, PolarsResult};

enum Container<'a> {
    Object {
        keys: BTreeSet<Cow<'a, str>>,
        expecting_key: bool,
    },
    Array,
}

fn invalid(message: impl std::fmt::Display) -> PolarsError {
    PolarsError::ComputeError(format!("Invalid mapped JSON: {message}").into())
}

pub(super) fn admit_unique_json_objects(bytes: &[u8]) -> PolarsResult<()> {
    let mut containers = Vec::new();
    let mut string_start = None;
    let mut escaped = false;
    for (index, &byte) in bytes.iter().enumerate() {
        if let Some(start) = string_start {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                if let Some(Container::Object { keys, expecting_key }) = containers.last_mut() {
                    if *expecting_key {
                        let raw_key = &bytes[start + 1..index];
                        let key = if raw_key.contains(&b'\\') {
                            Cow::Owned(
                                serde_json::from_slice::<String>(&bytes[start..=index])
                                    .map_err(invalid)?,
                            )
                        } else {
                            Cow::Borrowed(std::str::from_utf8(raw_key).map_err(invalid)?)
                        };
                        if !keys.insert(key) {
                            return Err(invalid("duplicate JSON object key"));
                        }
                        *expecting_key = false;
                    }
                }
                string_start = None;
            }
            continue;
        }
        match byte {
            b'"' => string_start = Some(index),
            b'{' => containers.push(Container::Object {
                keys: BTreeSet::new(),
                expecting_key: true,
            }),
            b'[' => containers.push(Container::Array),
            b'}' | b']' => {
                if containers.pop().is_none() {
                    return Err(invalid("unmatched closing bracket"));
                }
            }
            b',' => {
                if let Some(Container::Object { expecting_key, .. }) = containers.last_mut() {
                    *expecting_key = true;
                }
            }
            _ => {}
        }
    }
    Ok(())
}
