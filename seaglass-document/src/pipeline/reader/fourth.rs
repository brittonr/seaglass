fn materialize_validation_items(
    doc: &automerge::AutoCommit,
    list: &automerge::ObjId,
) -> Result<Vec<seaglass_types::pipeline::validation_item::Validation>, crate::common::error::DocumentError> {
    let len = list_length(doc, list);
    let mut validations = Vec::with_capacity(len);

    for i in 0..len {
        let v_obj = get_list_map(doc, list, i)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("validation at index {i} is not a map"))
        })?;
        validations.push(materialize_validation_item(doc, &v_obj)?);
    }

    Ok(validations)
}

fn require_validation_item_string(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    field: &str,
) -> Result<String, crate::common::error::DocumentError> {
    get_string(doc, obj, field)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "pipeline validation item {field} must be a string"
        ))
    })
}

fn require_validation_item_bool(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    field: &str,
) -> Result<bool, crate::common::error::DocumentError> {
    get_bool(doc, obj, field)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!("pipeline validation item {field} must be a bool"))
    })
}

fn require_validation_item_u64(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    field: &str,
) -> Result<u64, crate::common::error::DocumentError> {
    require_present_u64(
        doc,
        obj,
        field,
        crate::common::error::DocumentError::MaterializeError(format!("pipeline validation item {field} must be a u64")),
    )
}

fn materialize_validation_item(doc: &automerge::AutoCommit, obj: &automerge::ObjId) -> Result<seaglass_types::pipeline::validation_item::Validation, crate::common::error::DocumentError> {
    debug_assert!(!super::schema::MODE.is_empty(), "validation mode key must not be empty");
    debug_assert!(!super::schema::TAGS.is_empty(), "validation tags key must not be empty");

    let mode_str = require_validation_item_string(doc, obj, super::schema::MODE)?;
    let mode = match mode_str.as_str() {
        "Strict" => seaglass_types::validation::ValidationMode::Strict,
        "Warn" => seaglass_types::validation::ValidationMode::Warn,
        "Collect" => seaglass_types::validation::ValidationMode::Collect,
        "Skip" => seaglass_types::validation::ValidationMode::Skip,
        "Fail" => seaglass_types::validation::ValidationMode::Fail,
        other => {
            return Err(crate::common::error::DocumentError::MaterializeError(format!(
                "pipeline validation mode '{other}' is invalid"
            )));
        }
    };

    let validation = seaglass_types::pipeline::validation_item::Validation {
        name: require_validation_item_string(doc, obj, super::schema::NAME)?,
        description: get_string(doc, obj, super::schema::DESCRIPTION)?,
        expression: get_string(doc, obj, super::schema::EXPRESSION)?,
        column: get_string(doc, obj, super::schema::COLUMN)?,
        severity: get_string(doc, obj, super::schema::SEVERITY)?,
        active: require_validation_item_bool(doc, obj, super::schema::ACTIVE)?,
        where_clause: get_string(doc, obj, super::schema::WHERE_CLAUSE)?,
        enabled: require_validation_item_bool(doc, obj, super::schema::ENABLED)?,
        error_message: require_validation_item_string(doc, obj, super::schema::ERROR_MESSAGE)?,
        mode,
        index: checked_u32(
            require_validation_item_u64(doc, obj, super::schema::INDEX)?,
            "validation.index",
        )?,
        color: get_string(doc, obj, super::schema::COLOR)?,
        tags: materialize_string_list(doc, obj, super::schema::TAGS)?,
    };
    validate_materialized_validation(&validation)?;
    Ok(validation)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_materialized_validation(validation: &seaglass_types::pipeline::validation_item::Validation) -> Result<(), crate::common::error::DocumentError> {
    if validation.name.is_empty() {
        return Err(crate::common::error::DocumentError::MaterializeError(
            "pipeline validation name must not be empty".to_string(),
        ));
    }
    validate_optional_validation_string_for_materialize(
        validation,
        validation.expression.as_deref(),
        "expression",
    )?;
    validate_optional_validation_string_for_materialize(
        validation,
        validation.column.as_deref(),
        "column",
    )?;
    validate_optional_validation_string_for_materialize(
        validation,
        validation.severity.as_deref(),
        "severity",
    )?;
    validate_optional_validation_string_for_materialize(
        validation,
        validation.where_clause.as_deref(),
        "where clause",
    )?;
    if validation.error_message.is_empty() {
        return Err(validation_materialize_error(
            validation,
            "error message must not be empty",
        ));
    }
    validate_optional_validation_string_for_materialize(
        validation,
        validation.color.as_deref(),
        "color",
    )?;
    if validation.tags.iter().any(String::is_empty) {
        return Err(validation_materialize_error(
            validation,
            "tag must not be empty",
        ));
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn validate_optional_validation_string_for_materialize(
    validation: &seaglass_types::pipeline::validation_item::Validation,
    value: Option<&str>,
    field: &str,
) -> Result<(), crate::common::error::DocumentError> {
    if value == Some("") {
        return Err(validation_materialize_error(
            validation,
            &format!("{field} must not be empty"),
        ));
    }

    Ok(())
}

fn validation_materialize_error(validation: &seaglass_types::pipeline::validation_item::Validation, detail: &str) -> crate::common::error::DocumentError {
    crate::common::error::DocumentError::MaterializeError(format!(
        "pipeline validation '{}' {detail}",
        validation.name
    ))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn materialize_string_list(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    key: &str,
) -> Result<Vec<String>, crate::common::error::DocumentError> {
    match get_list(doc, obj, key)? {
        Some(list) => {
            let len = list_length(doc, &list);
            let mut result = Vec::with_capacity(len);
            for i in 0..len {
                let item = get_list_string(doc, &list, i)?.ok_or_else(|| {
                    crate::common::error::DocumentError::MaterializeError(format!(
                        "pipeline {key} item at index {i} must be a string"
                    ))
                })?;
                result.push(item);
            }
            Ok(result)
        }
        None => Ok(Vec::new()),
    }
}
