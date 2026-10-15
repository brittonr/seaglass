/// Read a string value. Returns `Ok(None)` for missing keys.
pub fn get_string(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    key: &str,
) -> Result<Option<String>, crate::common::error::DocumentError> {
    match doc.get(obj, key) {
        Ok(Some((automerge::Value::Scalar(s), _))) => match s.as_ref() {
            automerge::ScalarValue::Str(smol) => Ok(Some(smol.to_string())),
            other => Err(crate::common::error::DocumentError::TypeMismatch {
                key: key.to_string(),
                expected: "string".to_string(),
                found: format!("{other:?}"),
            }),
        },
        Ok(None) => Ok(None),
        Ok(Some((automerge::Value::Object(_), _))) => Err(crate::common::error::DocumentError::TypeMismatch {
            key: key.to_string(),
            expected: "string".to_string(),
            found: "object".to_string(),
        }),
        Err(e) => Err(crate::common::error::DocumentError::MaterializeError(format!("get '{key}': {e}"))),
    }
}

/// Read an f64 value.
pub fn get_f64(doc: &automerge::AutoCommit, obj: &automerge::ObjId, key: &str) -> Result<Option<f64>, crate::common::error::DocumentError> {
    match doc.get(obj, key) {
        Ok(Some((automerge::Value::Scalar(s), _))) => match s.as_ref() {
            automerge::ScalarValue::F64(v) => Ok(Some(*v)),
            automerge::ScalarValue::Int(v) => Ok(Some(*v as f64)),
            automerge::ScalarValue::Uint(v) => Ok(Some(*v as f64)),
            other => Err(crate::common::error::DocumentError::TypeMismatch {
                key: key.to_string(),
                expected: "f64".to_string(),
                found: format!("{other:?}"),
            }),
        },
        Ok(None) => Ok(None),
        Ok(Some((automerge::Value::Object(_), _))) => Err(crate::common::error::DocumentError::TypeMismatch {
            key: key.to_string(),
            expected: "f64".to_string(),
            found: "object".to_string(),
        }),
        Err(e) => Err(crate::common::error::DocumentError::MaterializeError(format!("get '{key}': {e}"))),
    }
}

/// Read a u64 value.
pub fn get_u64(doc: &automerge::AutoCommit, obj: &automerge::ObjId, key: &str) -> Result<Option<u64>, crate::common::error::DocumentError> {
    match doc.get(obj, key) {
        Ok(Some((automerge::Value::Scalar(s), _))) => match s.as_ref() {
            automerge::ScalarValue::Uint(v) => Ok(Some(*v)),
            automerge::ScalarValue::Int(v) => Ok(Some(*v as u64)),
            other => Err(crate::common::error::DocumentError::TypeMismatch {
                key: key.to_string(),
                expected: "u64".to_string(),
                found: format!("{other:?}"),
            }),
        },
        Ok(None) => Ok(None),
        Ok(Some((automerge::Value::Object(_), _))) => Err(crate::common::error::DocumentError::TypeMismatch {
            key: key.to_string(),
            expected: "u64".to_string(),
            found: "object".to_string(),
        }),
        Err(e) => Err(crate::common::error::DocumentError::MaterializeError(format!("get '{key}': {e}"))),
    }
}

/// Read a bool value.
pub fn get_bool(doc: &automerge::AutoCommit, obj: &automerge::ObjId, key: &str) -> Result<Option<bool>, crate::common::error::DocumentError> {
    match doc.get(obj, key) {
        Ok(Some((automerge::Value::Scalar(s), _))) => match s.as_ref() {
            automerge::ScalarValue::Boolean(v) => Ok(Some(*v)),
            other => Err(crate::common::error::DocumentError::TypeMismatch {
                key: key.to_string(),
                expected: "bool".to_string(),
                found: format!("{other:?}"),
            }),
        },
        Ok(None) => Ok(None),
        Ok(Some((automerge::Value::Object(_), _))) => Err(crate::common::error::DocumentError::TypeMismatch {
            key: key.to_string(),
            expected: "bool".to_string(),
            found: "object".to_string(),
        }),
        Err(e) => Err(crate::common::error::DocumentError::MaterializeError(format!("get '{key}': {e}"))),
    }
}

/// Read a nested map object, returning its ObjId.
pub fn get_map(doc: &automerge::AutoCommit, obj: &automerge::ObjId, key: &str) -> Result<Option<automerge::ObjId>, crate::common::error::DocumentError> {
    match doc.get(obj, key) {
        Ok(Some((automerge::Value::Object(automerge::ObjType::Map), id))) => Ok(Some(id)),
        Ok(None) => Ok(None),
        Ok(Some((other, _))) => Err(crate::common::error::DocumentError::TypeMismatch {
            key: key.to_string(),
            expected: "map".to_string(),
            found: format!("{other:?}"),
        }),
        Err(e) => Err(crate::common::error::DocumentError::MaterializeError(format!("get '{key}': {e}"))),
    }
}

/// Read a nested list object, returning its ObjId.
pub fn get_list(doc: &automerge::AutoCommit, obj: &automerge::ObjId, key: &str) -> Result<Option<automerge::ObjId>, crate::common::error::DocumentError> {
    match doc.get(obj, key) {
        Ok(Some((automerge::Value::Object(automerge::ObjType::List), id))) => Ok(Some(id)),
        Ok(None) => Ok(None),
        Ok(Some((other, _))) => Err(crate::common::error::DocumentError::TypeMismatch {
            key: key.to_string(),
            expected: "list".to_string(),
            found: format!("{other:?}"),
        }),
        Err(e) => Err(crate::common::error::DocumentError::MaterializeError(format!("get '{key}': {e}"))),
    }
}

/// Get the length of a list object.
///
/// Tiger Style: `usize` stays at this collection boundary because Automerge
/// exposes list lengths in host indexing units.
pub(crate) fn list_length(doc: &automerge::AutoCommit, list: &automerge::ObjId) -> usize {
    doc.length(list)
}

// ---------------------------------------------------------------------------
// Writers
// ---------------------------------------------------------------------------

struct KeyWriteContext<'a> {
    key: &'a str,
    value_kind: &'a str,
}

fn scalar_write_error(
    error: automerge::AutomergeError,
    context: KeyWriteContext<'_>,
) -> crate::common::error::DocumentError {
    crate::common::error::DocumentError::HydrateError(format!(
        "write key '{}' ({}): {error}",
        context.key, context.value_kind
    ))
}

fn delete_error(error: automerge::AutomergeError, key: &str) -> crate::common::error::DocumentError {
    crate::common::error::DocumentError::HydrateError(format!("delete key '{key}': {error}"))
}

fn ensure_document_key(key: &str) -> Result<(), crate::common::error::DocumentError> {
    if key.is_empty() {
        return Err(crate::common::error::DocumentError::HydrateError(
            "document key must not be empty".to_string(),
        ));
    }

    Ok(())
}

fn list_insert_error(
    error: automerge::AutomergeError,
    index: usize,
    value_kind: &str,
) -> crate::common::error::DocumentError {
    crate::common::error::DocumentError::HydrateError(format!("insert list index {index} ({value_kind}): {error}"))
}

fn object_write_error(
    error: automerge::AutomergeError,
    context: KeyWriteContext<'_>,
) -> crate::common::error::DocumentError {
    crate::common::error::DocumentError::HydrateError(format!(
        "create {} at key '{}': {error}",
        context.value_kind, context.key
    ))
}

fn object_insert_error(
    error: automerge::AutomergeError,
    index: usize,
    object_kind: &str,
) -> crate::common::error::DocumentError {
    crate::common::error::DocumentError::HydrateError(format!(
        "insert {object_kind} at list index {index}: {error}"
    ))
}
