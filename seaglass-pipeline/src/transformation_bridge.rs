//! Bridge between the pipeline executor and transformation implementations.
//!
//! The pipeline crate doesn't own transformation registration — that's in
//! `seaglass-transformations`. This module keeps shell concerns such as
//! mapping-file resolution and timing outside the pure execution core.

use chrono::{DateTime, Utc};
use polars::prelude::Expr;
use seaglass_registry_model::TransformationArgs;
use seaglass_transform_polars::execution_owner::{
    available_names_from_metadata, execute_transformation_with_args_and_resolver,
};
use seaglass_types::errors::SchemaError;
use seaglass_types::pipeline::transformation::Transformation;
use std::collections::HashMap;
use std::time::Duration;
use tracing::debug;

const SLOW_TRANSFORMATION_LOG_THRESHOLD: Duration = Duration::from_millis(10);

/// Initialize the transformation registry with structured error reporting.
pub fn try_init_transformations() -> Result<(), SchemaError> {
    seaglass_transformations::init::try_init_builtin_transformations()
        .map(|_| ())
        .map_err(|error| {
            SchemaError::ConfigurationError(format!(
                "failed to initialize built-in transformations: {error}"
            ))
        })
}

/// Initialize the transformation registry and panic on failure.
///
/// This compatibility wrapper is intended for tests and explicit fail-fast
/// binaries. Production execution paths should call [`try_init_transformations`].
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_panic,
        reason = "documented fail-fast compatibility wrapper"
    )
)]
pub fn init_transformations() {
    if let Err(error) = try_init_transformations() {
        panic!("{error}");
    }
}

fn mapping_source_schema_error(error: crate::mapping::source::Error) -> SchemaError {
    SchemaError::InvalidParameterValue {
        parameter: "mapping_path".to_string(),
        value: error.reference().to_string(),
        reason: error.to_string(),
    }
}

fn params_without_source_effect(
    type_name: &str,
    params: &HashMap<String, String>,
) -> Result<HashMap<String, String>, SchemaError> {
    crate::mapping::source::prepare_params(
        type_name,
        params,
        None,
        crate::mapping::source::Limit::default(),
    )
    .map_err(mapping_source_schema_error)
}

fn params_with_source_port(
    type_name: &str,
    params: &HashMap<String, String>,
    port: &mut dyn crate::mapping::source::Port,
) -> Result<HashMap<String, String>, SchemaError> {
    let limit = crate::mapping::source::Limit::default();
    let request = crate::mapping::source::request(type_name, params, limit)
        .map_err(mapping_source_schema_error)?;
    let observation = request
        .as_ref()
        .map(|request| port.resolve(request))
        .transpose()
        .map_err(mapping_source_schema_error)?;
    crate::mapping::source::prepare_params(type_name, params, observation.as_ref(), limit)
        .map_err(mapping_source_schema_error)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(tigerstyle::ambient_clock, reason = "transformation debug timing read")
)]
fn transformation_start_time() -> web_time::Instant {
    web_time::Instant::now()
}

fn build_resolved_transformation_args(
    transformation: &Transformation,
    params: HashMap<String, String>,
) -> TransformationArgs {
    TransformationArgs {
        column: transformation.column.clone(),
        params,
        where_clause: transformation.where_clause.clone(),
    }
}

fn raw_transformation_params(transformation: &Transformation) -> HashMap<String, String> {
    debug_assert!(!transformation.type_name.as_str().is_empty());
    debug_assert!(transformation
        .params
        .as_ref()
        .is_none_or(|params| params.keys().all(|key| !key.trim().is_empty())));
    transformation.params.clone().unwrap_or_default()
}

/// Execute a transformation from already supplied content without source effects.
pub fn execute_transformation_expr(transformation: &Transformation) -> Result<Expr, SchemaError> {
    let raw_params = raw_transformation_params(transformation);
    let params = params_without_source_effect(transformation.type_name.as_str(), &raw_params)?;
    let args = build_resolved_transformation_args(transformation, params);
    execute_transformation_args_with_timing(transformation, &args)
}

/// Execute a transformation through an explicit mapping source port.
pub fn execute_transformation_expr_with_mapping_source(
    transformation: &Transformation,
    port: &mut dyn crate::mapping::source::Port,
) -> Result<Expr, SchemaError> {
    let raw_params = raw_transformation_params(transformation);
    let params = params_with_source_port(transformation.type_name.as_str(), &raw_params, port)?;
    let args = build_resolved_transformation_args(transformation, params);
    execute_transformation_args_with_timing(transformation, &args)
}

/// Shell entrypoint that selects the admitted platform mapping source adapter.
pub fn execute_transformation_expr_in_shell(
    transformation: &Transformation,
) -> Result<Expr, SchemaError> {
    #[cfg(not(target_arch = "wasm32"))]
    let mut port = crate::mapping::source::Adapter;
    #[cfg(target_arch = "wasm32")]
    let mut port = crate::mapping::source::UnsupportedAdapter;
    execute_transformation_expr_with_mapping_source(transformation, &mut port)
}

/// Execute a transformation with an explicit timestamp and supplied content only.
pub fn execute_transformation_expr_at(
    transformation: &Transformation,
    now_utc: DateTime<Utc>,
) -> Result<Expr, SchemaError> {
    let raw_params = raw_transformation_params(transformation);
    let params = params_without_source_effect(transformation.type_name.as_str(), &raw_params)?;
    execute_transformation_expr_at_with_params(transformation, params, now_utc)
}

/// Execute a timestamped transformation through an explicit mapping source port.
pub fn execute_transformation_expr_at_with_mapping_source(
    transformation: &Transformation,
    now_utc: DateTime<Utc>,
    port: &mut dyn crate::mapping::source::Port,
) -> Result<Expr, SchemaError> {
    let raw_params = raw_transformation_params(transformation);
    let params = params_with_source_port(transformation.type_name.as_str(), &raw_params, port)?;
    execute_transformation_expr_at_with_params(transformation, params, now_utc)
}

/// Timestamped shell entrypoint with an admitted platform source adapter.
pub fn execute_transformation_expr_at_in_shell(
    transformation: &Transformation,
    now_utc: DateTime<Utc>,
) -> Result<Expr, SchemaError> {
    #[cfg(not(target_arch = "wasm32"))]
    let mut port = crate::mapping::source::Adapter;
    #[cfg(target_arch = "wasm32")]
    let mut port = crate::mapping::source::UnsupportedAdapter;
    execute_transformation_expr_at_with_mapping_source(transformation, now_utc, &mut port)
}

fn execute_transformation_expr_at_with_params(
    transformation: &Transformation,
    params: HashMap<String, String>,
    now_utc: DateTime<Utc>,
) -> Result<Expr, SchemaError> {
    let args = build_resolved_transformation_args(transformation, params);
    if transformation.type_name == seaglass_types::parsed::TransformationType::ComputedColumn {
        return execute_computed_column_at(&args, now_utc);
    }
    execute_transformation_args_with_timing(transformation, &args)
}

fn execute_computed_column_at(
    args: &TransformationArgs,
    now_utc: DateTime<Utc>,
) -> Result<Expr, SchemaError> {
    let transformation = seaglass_transform_polars::implementations::data_ops::computed_column::ComputedColumnTransformation;
    transformation.execute_at(args, now_utc)
}

fn execute_transformation_args_with_timing(
    transformation: &Transformation,
    args: &TransformationArgs,
) -> Result<Expr, SchemaError> {
    let start_time = transformation_start_time();
    let result = execute_transformation_with_args_and_resolver(
        transformation.type_name.as_str(),
        args,
        seaglass_transformations::registry::get_transformation,
        || {
            seaglass_transformations::registry::list_transformations()
                .map(|metadata| available_names_from_metadata(&metadata))
        },
    );
    let computation_time = start_time.elapsed();

    if computation_time > SLOW_TRANSFORMATION_LOG_THRESHOLD {
        debug!(
            "Transformation '{}' on column '{}' took {:?}",
            transformation.type_name, transformation.column, computation_time
        );
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use polars::prelude::{df, DataType, IntoLazy, TimeUnit};
    use seaglass_dataframe_model::polars_engine::InMemoryCollect;
    use seaglass_types::errors::SchemaError;
    use seaglass_types::pipeline::transformation::Transformation;
    use std::collections::HashMap;

    const UNKNOWN_TYPE_CONVERSION: &str = "DefinitelyMissingTypeConversion";

    fn collect_converted_dtype(
        transformation: Transformation,
        values: &[&str],
    ) -> Result<DataType, Box<dyn std::error::Error>> {
        try_init_transformations()?;
        let expression = execute_transformation_expr(&transformation)?.alias("value");
        let output = df!("value" => values)?
            .lazy()
            .select([expression])
            .collect_in_memory()?;
        Ok(output.column("value")?.dtype().clone())
    }

    fn conversion_with_params(type_name: &str, params: HashMap<String, String>) -> Transformation {
        Transformation::new(type_name, "value", "convert value").with_params(params)
    }

    #[test]
    fn pipeline_bridge_executes_scalar_type_conversions() -> Result<(), Box<dyn std::error::Error>>
    {
        let conversions = [
            ("ToInt", DataType::Int64, vec!["1", "2", "3"]),
            ("ToFloat", DataType::Float64, vec!["1.5", "2.25", "3.75"]),
            ("ToString", DataType::String, vec!["1", "2", "3"]),
            ("ToBoolean", DataType::Boolean, vec!["true", "false", "yes"]),
        ];

        for (type_name, expected_dtype, values) in conversions {
            let actual_dtype = collect_converted_dtype(
                Transformation::new(type_name, "value", "convert value"),
                &values,
            )?;
            assert_eq!(
                actual_dtype, expected_dtype,
                "{type_name} should execute through bridge"
            );
        }

        Ok(())
    }

    #[test]
    fn pipeline_bridge_rejects_unknown_type_conversion() -> Result<(), Box<dyn std::error::Error>> {
        try_init_transformations()?;
        let transformation = Transformation::new(
            UNKNOWN_TYPE_CONVERSION,
            "value",
            "missing type conversion should fail",
        );

        let error = execute_transformation_expr(&transformation)
            .expect_err("unknown type conversion must return a structured schema error");

        assert!(matches!(error, SchemaError::InvalidTransformationType(_)));
        assert!(error.to_string().contains(UNKNOWN_TYPE_CONVERSION));
        assert!(error.to_string().contains("Available transformations"));

        Ok(())
    }

    #[test]
    fn pipeline_bridge_executes_date_and_datetime_conversions(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut date_params = HashMap::new();
        date_params.insert("format".to_string(), "%Y-%m-%d".to_string());
        let date_dtype = collect_converted_dtype(
            conversion_with_params("ToDate", date_params),
            &["2026-05-11", "2026-05-12"],
        )?;
        assert_eq!(date_dtype, DataType::Date);

        let mut datetime_params = HashMap::new();
        datetime_params.insert("format".to_string(), "%Y-%m-%d %H:%M:%S".to_string());
        let datetime_dtype = collect_converted_dtype(
            conversion_with_params("ToDateTime", datetime_params),
            &["2026-05-11 12:30:00", "2026-05-12 08:15:00"],
        )?;
        assert_eq!(
            datetime_dtype,
            DataType::Datetime(TimeUnit::Microseconds, None)
        );

        Ok(())
    }

    struct StaticMappingSource {
        content: String,
    }

    impl crate::mapping::source::Port for StaticMappingSource {
        fn resolve(
            &mut self,
            request: &crate::mapping::source::Request,
        ) -> Result<crate::mapping::source::Observation, crate::mapping::source::Error> {
            Ok(crate::mapping::source::Observation {
                reference: request.reference.clone(),
                byte_count: u64::try_from(self.content.len())
                    .expect("test content length should fit"),
                content: self.content.clone(),
            })
        }
    }

    struct DeniedMappingSource;

    impl crate::mapping::source::Port for DeniedMappingSource {
        fn resolve(
            &mut self,
            request: &crate::mapping::source::Request,
        ) -> Result<crate::mapping::source::Observation, crate::mapping::source::Error> {
            Err(crate::mapping::source::Error::Denied {
                reference: request.reference.clone(),
            })
        }
    }

    fn file_mapping_params() -> HashMap<String, String> {
        HashMap::from([
            ("mapping_source".to_string(), "file".to_string()),
            ("mapping_path".to_string(), "mapping.ncl".to_string()),
        ])
    }

    #[test]
    fn pure_preparation_rejects_unsupplied_file_content() {
        let error = params_without_source_effect("Mapping", &file_mapping_params())
            .expect_err("file-backed mapping should require a source observation");

        assert!(error.to_string().contains("content was required"));
        assert!(error.to_string().contains("mapping.ncl"));
    }

    #[test]
    fn denied_port_fails_before_transformation_dispatch() {
        let mut port = DeniedMappingSource;
        let error = params_with_source_port("Mapping", &file_mapping_params(), &mut port)
            .expect_err("denied source should fail before dispatch");

        assert!(error.to_string().contains("access was denied"));
        assert!(error.to_string().contains("mapping.ncl"));
    }

    #[test]
    fn explicit_port_supplies_file_content() -> Result<(), SchemaError> {
        let mut port = StaticMappingSource {
            content: "{\"mappings\":[]}".to_string(),
        };
        let prepared = params_with_source_port("Mapping", &file_mapping_params(), &mut port)?;

        assert_eq!(
            prepared.get("mapping_path").map(String::as_str),
            Some("{\"mappings\":[]}")
        );
        assert_eq!(
            prepared.get("mapping_source").map(String::as_str),
            Some("file")
        );
        Ok(())
    }
}
