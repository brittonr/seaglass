#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn hydrate_transformation(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    t: &seaglass_types::pipeline::transformation::Transformation,
) -> Result<(), crate::common::error::DocumentError> {
    validate_transformation_for_hydration(None, t)?;

    put_string(doc, obj, super::schema::TYPE_NAME, Some(t.type_name.as_str()))?;
    put_string(doc, obj, super::schema::COLUMN, Some(&t.column))?;
    put_string(doc, obj, super::schema::DESCRIPTION, Some(&t.description))?;
    put_bool(doc, obj, super::schema::ENABLED, t.enabled)?;
    put_u64(doc, obj, super::schema::INDEX, t.index as u64)?;

    if let Some(ref params) = t.params {
        let params_obj = put_map(doc, obj, super::schema::PARAMS)?;
        // Sort keys for deterministic ordering
        let mut sorted_keys: Vec<&String> = params.keys().collect();
        sorted_keys.sort();
        for key in sorted_keys {
            if let Some(val) = params.get(key) {
                put_string(doc, &params_obj, key, Some(val))?;
            }
        }
    }

    put_string(doc, obj, super::schema::WHERE_CLAUSE, t.where_clause.as_deref())?;

    if let Some(ref validate) = t.validate {
        let val_obj = put_map(doc, obj, super::schema::VALIDATE)?;
        hydrate_transformation_validation(doc, &val_obj, validate)?;
    }

    let (output_str, output_kind) = match &t.output_mode {
        seaglass_types::pipeline::transformation::OutputMode::Replace => ("replace", None),
        seaglass_types::pipeline::transformation::OutputMode::NewColumn => ("newcolumn", None),
        seaglass_types::pipeline::transformation::OutputMode::CustomColumn(name) => {
            (name.as_str(), Some("customcolumn"))
        }
    };
    put_string(doc, obj, super::schema::OUTPUT_MODE, Some(output_str))?;
    put_string(doc, obj, super::schema::OUTPUT_MODE_KIND, output_kind)
}

fn hydrate_transformation_validation(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    val: &seaglass_types::validation::TransformationValidation,
) -> Result<(), crate::common::error::DocumentError> {
    put_string(doc, obj, super::schema::PATTERN, val.pattern.as_deref())?;
    put_string(doc, obj, super::schema::MESSAGE, val.message.as_deref())?;
    put_string(doc, obj, super::schema::CUSTOM, val.custom.as_deref())
}

pub(crate) fn hydrate_validation_into(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    v: &seaglass_types::pipeline::validation_item::Validation,
) -> Result<(), crate::common::error::DocumentError> {
    put_string(doc, obj, super::schema::NAME, Some(&v.name))?;
    put_string(doc, obj, super::schema::DESCRIPTION, v.description.as_deref())?;
    put_string(doc, obj, super::schema::EXPRESSION, v.expression.as_deref())?;
    put_string(doc, obj, super::schema::COLUMN, v.column.as_deref())?;
    put_string(doc, obj, super::schema::SEVERITY, v.severity.as_deref())?;
    put_bool(doc, obj, super::schema::ACTIVE, v.active)?;
    put_string(doc, obj, super::schema::WHERE_CLAUSE, v.where_clause.as_deref())?;
    put_bool(doc, obj, super::schema::ENABLED, v.enabled)?;
    put_string(doc, obj, super::schema::ERROR_MESSAGE, Some(&v.error_message))?;
    put_string(doc, obj, super::schema::MODE, Some(&format!("{:?}", v.mode)))?;
    put_u64(doc, obj, super::schema::INDEX, v.index as u64)?;
    put_string(doc, obj, super::schema::COLOR, v.color.as_deref())?;

    let tags_list = put_list(doc, obj, super::schema::TAGS)?;
    for (i, tag) in v.tags.iter().enumerate() {
        insert_string_in_list(doc, &tags_list, i, tag.as_str())?;
    }

    Ok(())
}
