struct RequiredText<'a> {
    field: &'static str,
    value: &'a str,
}

struct SdkEntryLimit(u32);

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked collection counts use stable non-const conversion APIs"
    )
)]
fn validate_sdk_parameter_count(schema: &ParameterSchema) -> Result<(), SdkBuildError> {
    if schema.fields.len() > limit_to_usize(SdkEntryLimit(DEFAULT_MAX_PARAMETERS)) {
        return Err(SdkBuildError {
            field: "parameter_schema",
            message: "exceeds SDK parameter limit",
        });
    }
    Ok(())
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked collection counts use stable non-const conversion APIs"
    )
)]
fn validate_sdk_field_count(schema: &TableSchema) -> Result<(), SdkBuildError> {
    if schema.fields.len() > limit_to_usize(SdkEntryLimit(DEFAULT_MAX_PARAMETERS)) {
        return Err(SdkBuildError {
            field: "table_schema",
            message: "exceeds SDK field limit",
        });
    }
    Ok(())
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked platform-width conversion uses stable non-const TryFrom"
    )
)]
fn limit_to_usize(limit: SdkEntryLimit) -> usize {
    match usize::try_from(limit.0) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

fn require_non_empty(request: RequiredText<'_>) -> Result<(), SdkBuildError> {
    if request.value.trim().is_empty() {
        return Err(SdkBuildError {
            field: request.field,
            message: "must not be empty",
        });
    }
    Ok(())
}
