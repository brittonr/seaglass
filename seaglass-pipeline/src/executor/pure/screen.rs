//! Pure redaction screening for execution receipts and failure diagnostics.

type ReceiptError = super::super::audit_receipt::AuditReceiptError;

/// Sentinel stored in receipts in place of a diagnostic that cannot be published.
pub const REDACTED_DIAGNOSTIC: &str = "redacted:sensitive_diagnostic";

const FORBIDDEN_RECEIPT_KEYS: &[&str] = &[
    "credential",
    "cookie",
    "password",
    "raw_row",
    "secret",
    "token",
];

const FORBIDDEN_RECEIPT_VALUE_MARKERS: &[&str] = &[
    "Bearer ",
    "cookie=",
    "credential=",
    "password=",
    "raw_row=",
    "secret=",
    "sensitive_column=",
    "token=",
];

const MAX_PROJECTION_NODES: usize = 1_000_000;

struct PendingProjectionQueue<'a> {
    items: Vec<(String, &'a serde_json::Value)>,
}

pub(in crate::executor) fn validate_redacted_receipt_projection(
    projection: &serde_json::Value,
) -> Result<(), ReceiptError> {
    let mut pending = PendingProjectionQueue {
        items: Vec::with_capacity(16),
    };
    pending.items.push((String::new(), projection));
    let mut visited_count: usize = 0;
    while let Some((path, value)) = pending.items.pop() {
        visited_count = visited_count.saturating_add(1);
        debug_assert!(visited_count <= MAX_PROJECTION_NODES);
        if visited_count > MAX_PROJECTION_NODES {
            return Err(ReceiptError::NonRedactedMaterial {
                reason: "receipt projection exceeded bounded inspection budget".to_string(),
            });
        }
        visit_projection_node(&path, value, &mut pending)?;
    }
    debug_assert_eq!(pending.items.len(), 0);
    Ok(())
}

fn visit_projection_node<'a>(
    path: &str,
    value: &'a serde_json::Value,
    pending: &mut PendingProjectionQueue<'a>,
) -> Result<(), ReceiptError> {
    let start_len = pending.items.len();
    match value {
        serde_json::Value::Array(values) => {
            pending.items.reserve(values.len());
            for (index, item) in values.iter().enumerate() {
                pending.items.push((format!("{path}/{index}"), item));
            }
        }
        serde_json::Value::Object(fields) => {
            pending.items.reserve(fields.len());
            for (key, field_value) in fields {
                if FORBIDDEN_RECEIPT_KEYS
                    .iter()
                    .any(|marker| contains_ascii_case_insensitive(key, marker.as_bytes()))
                {
                    return Err(ReceiptError::NonRedactedMaterial {
                        reason: annotate_receipt_path(
                            format!("forbidden field name {key:?}"),
                            path,
                        ),
                    });
                }
                pending.items.push((format!("{path}/{key}"), field_value));
            }
        }
        serde_json::Value::String(text) => {
            validate_redacted_receipt_string(text)
                .map_err(|error| annotate_receipt_error(error, path))?;
        }
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {}
    }
    debug_assert!(pending.items.len() >= start_len);
    debug_assert!(pending.items.len() <= MAX_PROJECTION_NODES);
    Ok(())
}

fn annotate_receipt_path(reason: String, path: &str) -> String {
    if path.is_empty() {
        return reason;
    }
    format!("{path}: {reason}")
}

pub(super) fn annotate_receipt_error(error: ReceiptError, path: &str) -> ReceiptError {
    match error {
        ReceiptError::NonRedactedMaterial { reason } => ReceiptError::NonRedactedMaterial {
            reason: annotate_receipt_path(reason, path),
        },
        other => other,
    }
}

fn contains_ascii_case_insensitive(text: &str, marker_bytes: &[u8]) -> bool {
    marker_bytes.is_empty()
        || text
            .as_bytes()
            .windows(marker_bytes.len())
            .any(|candidate| candidate.eq_ignore_ascii_case(marker_bytes))
}

/// Pure: whether a receipt field may carry `text` verbatim.
///
/// Callers that publish file identities use this to hash a path the guard would reject
/// instead of failing every run whose input list names one.
pub(crate) fn is_receipt_safe_text(text: &str) -> bool {
    validate_redacted_receipt_string(text).is_ok()
}

pub(in crate::executor) fn validate_redacted_receipt_string(
    text: &str,
) -> Result<(), ReceiptError> {
    debug_assert_ne!(FORBIDDEN_RECEIPT_VALUE_MARKERS.len(), 0);
    if text.contains("://") {
        return Err(ReceiptError::NonRedactedMaterial {
            reason: "raw URL is present".to_string(),
        });
    }
    if looks_like_private_path(text) {
        return Err(ReceiptError::NonRedactedMaterial {
            reason: "absolute private path is present".to_string(),
        });
    }
    if let Some(marker) = FORBIDDEN_RECEIPT_VALUE_MARKERS
        .iter()
        .find(|marker| contains_ascii_case_insensitive(text, marker.as_bytes()))
    {
        return Err(ReceiptError::NonRedactedMaterial {
            reason: format!("forbidden sensitive marker {marker:?} is present"),
        });
    }
    if seaglass_kernel::pipeline::free_text_contains_inline_credentials(text) {
        return Err(ReceiptError::NonRedactedMaterial {
            reason: "inline credential material is present".to_string(),
        });
    }
    debug_assert!(!text.contains("://"));
    Ok(())
}

pub(crate) fn redacted_receipt_diagnostic(text: &str) -> String {
    if validate_redacted_receipt_string(text).is_err() {
        REDACTED_DIAGNOSTIC.to_string()
    } else {
        text.to_string()
    }
}

/// Flags any `/`-prefixed token at a word boundary, so a diagnostic echoing a JSON pointer,
/// a `/regex/`, or an absolute path is withheld whole.
fn looks_like_private_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    if is_root_path_prefix(bytes) {
        return true;
    }

    let mut is_at_boundary = true;
    for (offset_bytes, character) in text.char_indices() {
        debug_assert!(offset_bytes < text.len());
        if is_at_boundary && is_embedded_absolute_path(&text[offset_bytes..], character) {
            return true;
        }
        // Closing brackets do not start paths: preserve sum(value)/count(value).
        is_at_boundary = is_path_boundary_char(character);
    }
    debug_assert!(!is_root_path_prefix(bytes));
    false
}

const fn is_root_path_prefix(bytes: &[u8]) -> bool {
    matches!(bytes.first(), Some(b'/' | b'\\'))
        || (bytes.len() >= 3 && bytes[1] == b':' && matches!(bytes[2], b'/' | b'\\'))
}

pub(super) fn is_embedded_absolute_path(candidate: &str, first_char: char) -> bool {
    let candidate_bytes = candidate.as_bytes();
    match first_char {
        '/' => candidate
            .strip_prefix('/')
            .and_then(|tail| tail.chars().next())
            .is_some_and(|next| {
                !next.is_whitespace()
                    && !matches!(next, '\'' | '"' | '`' | ')' | ']' | '}' | ',' | ';')
            }),
        '\\' => candidate.starts_with("\\\\"),
        _ if first_char.is_ascii_alphabetic() => {
            candidate_bytes.len() >= 3
                && candidate_bytes[1] == b':'
                && matches!(candidate_bytes[2], b'/' | b'\\')
        }
        _ => false,
    }
}

const fn is_path_boundary_char(character: char) -> bool {
    character.is_whitespace()
        || matches!(
            character,
            '\'' | '"' | '`' | '(' | '[' | '{' | '=' | ':' | ',' | ';'
        )
}
