/// Put a string value. If `value` is `None`, deletes the key.
pub fn put_string(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    key: &str,
    value: Option<&str>,
) -> Result<(), crate::common::error::DocumentError> {
    ensure_document_key(key)?;

    match value {
        Some(v) => doc.put(obj, key, v).map_err(|error| {
            scalar_write_error(
                error,
                KeyWriteContext {
                    key,
                    value_kind: "string",
                },
            )
        }),
        None => doc
            .delete(obj, key)
            .map_err(|error| delete_error(error, key)),
    }
}

/// Put an f64 value.
pub fn put_f64(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    key: &str,
    value: f64,
) -> Result<(), crate::common::error::DocumentError> {
    ensure_document_key(key)?;
    doc.put(obj, key, value).map_err(|error| {
        scalar_write_error(
            error,
            KeyWriteContext {
                key,
                value_kind: "f64",
            },
        )
    })
}

/// Put a u64 value.
pub fn put_u64(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    key: &str,
    value: u64,
) -> Result<(), crate::common::error::DocumentError> {
    ensure_document_key(key)?;
    doc.put(obj, key, value).map_err(|error| {
        scalar_write_error(
            error,
            KeyWriteContext {
                key,
                value_kind: "u64",
            },
        )
    })
}

/// Put a bool value.
pub fn put_bool(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    key: &str,
    value: bool,
) -> Result<(), crate::common::error::DocumentError> {
    ensure_document_key(key)?;
    doc.put(obj, key, value).map_err(|error| {
        scalar_write_error(
            error,
            KeyWriteContext {
                key,
                value_kind: "bool",
            },
        )
    })
}

/// Put an i64 value.
pub fn put_i64(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    key: &str,
    value: i64,
) -> Result<(), crate::common::error::DocumentError> {
    ensure_document_key(key)?;
    doc.put(obj, key, value).map_err(|error| {
        scalar_write_error(
            error,
            KeyWriteContext {
                key,
                value_kind: "i64",
            },
        )
    })
}

/// Create an empty nested map at `key`, returning its ObjId.
pub fn put_map(doc: &mut automerge::AutoCommit, obj: &automerge::ObjId, key: &str) -> Result<automerge::ObjId, crate::common::error::DocumentError> {
    ensure_document_key(key)?;
    doc.put_object(obj, key, automerge::ObjType::Map).map_err(|error| {
        object_write_error(
            error,
            KeyWriteContext {
                key,
                value_kind: "map",
            },
        )
    })
}

/// Create an empty nested list at `key`, returning its ObjId.
pub fn put_list(doc: &mut automerge::AutoCommit, obj: &automerge::ObjId, key: &str) -> Result<automerge::ObjId, crate::common::error::DocumentError> {
    ensure_document_key(key)?;
    doc.put_object(obj, key, automerge::ObjType::List).map_err(|error| {
        object_write_error(
            error,
            KeyWriteContext {
                key,
                value_kind: "list",
            },
        )
    })
}

/// Insert an empty map into a list, returning its ObjId.
///
/// Tiger Style: `index` remains `usize` because this is a direct Automerge list
/// indexing boundary, not business-logic state.
pub(crate) fn insert_map_in_list(
    doc: &mut automerge::AutoCommit,
    list: &automerge::ObjId,
    index: usize,
) -> Result<automerge::ObjId, crate::common::error::DocumentError> {
    doc.insert_object(list, index, automerge::ObjType::Map)
        .map_err(|error| object_insert_error(error, index, "map"))
}

/// Insert a string into a list.
///
/// Tiger Style: `index` remains `usize` because this is a direct Automerge list
/// indexing boundary, not business-logic state.
pub(crate) fn insert_string_in_list(
    doc: &mut automerge::AutoCommit,
    list: &automerge::ObjId,
    index: usize,
    value: &str,
) -> Result<(), crate::common::error::DocumentError> {
    doc.insert(list, index, value)
        .map_err(|error| list_insert_error(error, index, "string"))
}

// ---------------------------------------------------------------------------
// List item readers (by index)
// ---------------------------------------------------------------------------

/// Read a map item from a list by index.
///
/// Tiger Style: `index` remains `usize` because this is a direct Automerge list
/// indexing boundary, not business-logic state.
pub(crate) fn get_list_map(
    doc: &automerge::AutoCommit,
    list: &automerge::ObjId,
    index: usize,
) -> Result<Option<automerge::ObjId>, crate::common::error::DocumentError> {
    match doc.get(list, index) {
        Ok(Some((automerge::Value::Object(automerge::ObjType::Map), id))) => Ok(Some(id)),
        Ok(None) => Ok(None),
        Ok(Some((other, _))) => Err(crate::common::error::DocumentError::TypeMismatch {
            key: format!("[{index}]"),
            expected: "map".to_string(),
            found: format!("{other:?}"),
        }),
        Err(e) => Err(crate::common::error::DocumentError::MaterializeError(format!(
            "get [{index}]: {e}"
        ))),
    }
}

/// Read a string item from a list by index.
///
/// Tiger Style: `index` remains `usize` because this is a direct Automerge list
/// indexing boundary, not business-logic state.
pub(crate) fn get_list_string(
    doc: &automerge::AutoCommit,
    list: &automerge::ObjId,
    index: usize,
) -> Result<Option<String>, crate::common::error::DocumentError> {
    match doc.get(list, index) {
        Ok(Some((automerge::Value::Scalar(s), _))) => match s.as_ref() {
            automerge::ScalarValue::Str(smol) => Ok(Some(smol.to_string())),
            other => Err(crate::common::error::DocumentError::TypeMismatch {
                key: format!("[{index}]"),
                expected: "string".to_string(),
                found: format!("{other:?}"),
            }),
        },
        Ok(None) => Ok(None),
        Ok(Some((other, _))) => Err(crate::common::error::DocumentError::TypeMismatch {
            key: format!("[{index}]"),
            expected: "string".to_string(),
            found: format!("{other:?}"),
        }),
        Err(e) => Err(crate::common::error::DocumentError::MaterializeError(format!(
            "get [{index}]: {e}"
        ))),
    }
}
