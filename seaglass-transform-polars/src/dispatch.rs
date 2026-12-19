//! Polars expression dispatch helpers for transformation backends.

use polars::prelude::Expr;
type SchemaError = seaglass_types::errors::SchemaError;
use seaglass_types::registry::ArcTransformation;
use std::fmt::Display;

/// Result returned by transformation lookup adapters.
pub type TransformationLookupResult<E> = Result<Option<ArcTransformation>, E>;

/// Result returned by available-name adapters.
pub type AvailableNamesResult<E> = Result<Vec<String>, E>;

/// Build backend-specific execution arguments from a pipeline transformation.
pub fn build_transformation_args(
    transformation: &seaglass_types::pipeline::Transformation,
) -> Result<seaglass_registry_model::TransformationArgs, SchemaError> {
    let params = transformation.params.clone().unwrap_or_default();
    let args = seaglass_registry_model::TransformationArgs {
        column: transformation.column.clone(),
        params,
        where_clause: transformation.where_clause.clone(),
    };
    validate_execution_inputs(transformation.type_name.as_str(), &args)?;
    Ok(args)
}

/// Validate execution inputs against shared registry/plugin bounds.
pub fn validate_execution_inputs(
    type_name: &str,
    args: &seaglass_registry_model::TransformationArgs,
) -> Result<(), SchemaError> {
    debug_assert!(args.params.len() <= args.params.capacity());
    debug_assert!(args.params.keys().all(|key| !key.trim().is_empty()));
    if type_name.trim().is_empty() {
        return Err(SchemaError::InvalidTransformationType(
            "transformation type must not be empty".to_string(),
        ));
    }
    if args.params.len() > seaglass_registry_model::limits::MAX_PARAMETERS_PER_TRANSFORMATION_USIZE
    {
        return Err(SchemaError::InvalidTransformationType(format!(
            "transformation has {} parameters but maximum is {}",
            args.params.len(),
            seaglass_registry_model::limits::MAX_PARAMETERS_PER_TRANSFORMATION,
        )));
    }
    if args.column.len() > seaglass_registry_model::limits::MAX_COLUMN_NAME_BYTES_USIZE {
        return Err(SchemaError::InvalidTransformationType(format!(
            "column name has {} bytes but maximum is {}",
            args.column.len(),
            seaglass_registry_model::limits::MAX_COLUMN_NAME_BYTES_USIZE,
        )));
    }
    Ok(())
}

/// Execute a pipeline transformation with caller-owned registry access.
pub fn execute_transformation_expr_with_resolver<E>(
    transformation: &seaglass_types::pipeline::Transformation,
    resolve: impl Fn(&str) -> TransformationLookupResult<E>,
    list_names: impl Fn() -> AvailableNamesResult<E>,
) -> Result<Expr, SchemaError>
where
    E: Display,
{
    let args = build_transformation_args(transformation)?;
    execute_transformation_with_args_and_resolver(
        transformation.type_name.as_str(),
        &args,
        resolve,
        list_names,
    )
}

/// Execute transformation args with caller-owned registry access.
pub fn execute_transformation_with_args_and_resolver<E>(
    type_name: &str,
    args: &seaglass_registry_model::TransformationArgs,
    resolve: impl Fn(&str) -> TransformationLookupResult<E>,
    list_names: impl Fn() -> AvailableNamesResult<E>,
) -> Result<Expr, SchemaError>
where
    E: Display,
{
    validate_execution_inputs(type_name, args)?;

    let transformation = resolve(type_name)
        .map_err(|error| SchemaError::InvalidTransformationType(error.to_string()))?;
    let Some(transformation) = transformation else {
        let listed = list_names();
        let hint = listed
            .as_ref()
            .ok()
            .map(|names| did_you_mean(type_name, names))
            .unwrap_or_default();
        let details = format_listed_names(listed);
        return Err(SchemaError::InvalidTransformationType(format!(
            "Unknown transformation type '{type_name}'{hint}{details}"
        )));
    };

    transformation.execute(args)
}

/// Format missing-transformation diagnostics from a backend registry.
pub fn format_missing_transformation_details<E>(
    list_names: impl Fn() -> AvailableNamesResult<E>,
) -> String
where
    E: Display,
{
    format_listed_names(list_names())
}

fn format_listed_names<E: Display>(listed: AvailableNamesResult<E>) -> String {
    match listed {
        Ok(names) => format_available_names(&names),
        Err(error) => format!("\nCould not retrieve available transformations: {error}"),
    }
}

/// `; did you mean 'X'?` for the closest registered name, or nothing.
pub fn did_you_mean(type_name: &str, names: &[String]) -> String {
    let mut sorted: Vec<&str> = names.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    seaglass_registry_model::suggest::closest_name(type_name, sorted)
        .map(|known| format!("; did you mean '{known}'?"))
        .unwrap_or_default()
}

fn format_available_names(names: &[String]) -> String {
    assert!(names.len() <= seaglass_registry_model::limits::MAX_REGISTRY_ENTRIES_USIZE);
    if names.is_empty() {
        return "\nNo transformations available. The registry may not be initialized.".to_string();
    }

    format!(
        "\nAvailable transformations: {}\nUse 'seaglass-cli list-transformations' to see all available transformations with descriptions.",
        names.join(", ")
    )
}

/// Extract deterministic transformation names from metadata.
pub fn available_names_from_metadata(
    metadata: &[seaglass_registry_model::TransformationMetadata],
) -> Vec<String> {
    let mut names: Vec<String> = metadata.iter().map(|entry| entry.name.clone()).collect();
    names.sort();
    assert!(names.len() <= seaglass_registry_model::limits::MAX_REGISTRY_ENTRIES_USIZE);
    assert!(names.windows(2).all(|pair| pair[0] <= pair[1]));
    names
}

#[cfg(test)]
mod tests;
