//! Transform generator adapters for mapping transformation plans.
//!
//! Backend-neutral semantic planning is delegated to `seaglass-mapping-core`.
//! This module owns compatibility lowering into pipeline transformations and
//! Polars expression generation; it performs no file I/O or logging side effects.

use polars::prelude::*;
use seaglass_mapping_core::{
    MappingOutputIntent, MappingPlanError, MappingTransformIntent, MappingTransformPlanner,
};
use seaglass_transformations::registry::{
    ArcTransformation, GlobalTransformationRegistryProvider, TransformationArgs,
    TransformationRegistryProvider,
};
use seaglass_types::mapping_schema::{json_params_to_string, FieldMapping, FieldReference};
use seaglass_types::pipeline::{OutputMode, Transformation};
use thiserror::Error;

const DEFAULT_TRANSFORMATION_INDEX: u32 = 0;
const FACTORY_PARAM_DELIMITER: &str = ",";
const MAPPING_RENAME_TRANSFORMATION: &str = "RenameColumn";

/// Factory function type for creating transformations from parameters.
/// Injected by callers to avoid coupling mapping to services.
pub type TransformationFactoryFn =
    fn(&str, &str, &str, &str) -> Result<Transformation, Box<dyn std::error::Error>>;

#[derive(Error, Debug)]
pub enum TransformGeneratorError {
    #[error("Transformation not found in registry: {0}")]
    TransformationNotFound(String),

    #[error("Factory error: {0}")]
    FactoryError(String),

    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),

    #[error("Transformation catalog error: {0}")]
    CatalogError(String),

    #[error("Multiple source fields not supported for transformation: {0}")]
    MultipleSourcesNotSupported(String),

    #[error("Invalid output mode: {0}")]
    InvalidOutputMode(String),

    #[error("Polars error: {0}")]
    PolarsError(#[from] PolarsError),
}

pub struct TransformGenerator;

impl From<MappingPlanError> for TransformGeneratorError {
    fn from(error: MappingPlanError) -> Self {
        match error {
            MappingPlanError::MultipleSourcesNotSupported(name) => {
                Self::MultipleSourcesNotSupported(name)
            }
            MappingPlanError::InvalidConcatenate(message) => Self::InvalidParameter(message),
            MappingPlanError::InvalidRename(message) => Self::InvalidParameter(message),
            MappingPlanError::InvalidOutputMode(mode) => Self::InvalidOutputMode(mode),
        }
    }
}

impl TransformGenerator {
    /// Generate a Seaglass Transformation from a mapping field definition.
    pub fn generate_transformation(
        mapping: &FieldMapping,
    ) -> Result<Transformation, TransformGeneratorError> {
        let catalog = GlobalTransformationRegistryProvider;
        Self::generate_transformation_with_catalog(mapping, &catalog)
    }

    /// Generate a transformation through an explicit transformation catalog.
    pub fn generate_transformation_with_catalog<C: TransformationRegistryProvider + ?Sized>(
        mapping: &FieldMapping,
        catalog: &C,
    ) -> Result<Transformation, TransformGeneratorError> {
        if mapping.transformation_type != MAPPING_RENAME_TRANSFORMATION {
            let _registered = lookup_transformation(catalog, &mapping.transformation_type)?;
        }
        Self::transformation_from_mapping(mapping)
    }

    /// Adapter shell: delegate pure mapping-to-transformation planning to mapping core.
    fn transformation_from_mapping(
        mapping: &FieldMapping,
    ) -> Result<Transformation, TransformGeneratorError> {
        let intent = MappingTransformPlanner::intent_from_mapping(mapping)?;
        Self::generate_transformation_from_intent(&intent)
    }

    /// Lower a backend-neutral mapping intent into a Seaglass transformation.
    pub fn generate_transformation_from_intent(
        intent: &MappingTransformIntent,
    ) -> Result<Transformation, TransformGeneratorError> {
        pipeline_transformation_from_intent(intent)
    }

    /// Lower a backend-neutral mapping intent through an explicit catalog.
    pub fn generate_transformation_from_intent_with_catalog<
        C: TransformationRegistryProvider + ?Sized,
    >(
        intent: &MappingTransformIntent,
        catalog: &C,
    ) -> Result<Transformation, TransformGeneratorError> {
        let _registered = lookup_transformation(catalog, &intent.transformation_type)?;
        Self::generate_transformation_from_intent(intent)
    }

    /// Generate a Polars expression directly from a mapping (for preview/testing)
    pub fn generate_polars_expr(mapping: &FieldMapping) -> Result<Expr, TransformGeneratorError> {
        let catalog = GlobalTransformationRegistryProvider;
        Self::generate_polars_expr_with_catalog(mapping, &catalog)
    }

    /// Generate a Polars expression through an explicit transformation catalog.
    pub fn generate_polars_expr_with_catalog<C: TransformationRegistryProvider + ?Sized>(
        mapping: &FieldMapping,
        catalog: &C,
    ) -> Result<Expr, TransformGeneratorError> {
        let intent = MappingTransformPlanner::intent_from_mapping(mapping)?;
        Self::generate_polars_expr_from_intent_with_catalog(&intent, catalog)
    }

    /// Generate a Polars expression from a backend-neutral mapping intent.
    pub fn generate_polars_expr_from_intent(
        intent: &MappingTransformIntent,
    ) -> Result<Expr, TransformGeneratorError> {
        let catalog = GlobalTransformationRegistryProvider;
        Self::generate_polars_expr_from_intent_with_catalog(intent, &catalog)
    }

    /// Generate a Polars expression from a backend-neutral intent and explicit catalog.
    pub fn generate_polars_expr_from_intent_with_catalog<
        C: TransformationRegistryProvider + ?Sized,
    >(
        intent: &MappingTransformIntent,
        catalog: &C,
    ) -> Result<Expr, TransformGeneratorError> {
        if intent.transformation_type == MAPPING_RENAME_TRANSFORMATION {
            return Ok(col(&intent.source_column).alias(&intent.target_field));
        }
        let registry_transform = lookup_transformation(catalog, &intent.transformation_type)?;
        polars_expr_from_intent(intent, &registry_transform)
    }

    /// Create a transformation using an injected factory function.
    /// The factory_fn is typically `TransformationFactory::create_transformation`
    /// wrapped to return `Box<dyn Error>`.
    pub fn create_with_factory(
        mapping: &FieldMapping,
        factory_fn: TransformationFactoryFn,
    ) -> Result<Transformation, TransformGeneratorError> {
        // Get column
        let column = match &mapping.source_field {
            FieldReference::Single(field) => field.clone(),
            FieldReference::Multiple(_) => {
                return Err(TransformGeneratorError::MultipleSourcesNotSupported(
                    mapping.transformation_type.clone(),
                ));
            }
        };

        // Prepare parameters for factory
        let params_str = if let Some(params) = &mapping.params {
            let converted = json_params_to_string(params);

            // Convert to factory format (key=value pairs)
            converted
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(",")
        } else {
            String::new()
        };

        // Use injected factory to create transformation
        factory_fn(
            &mapping.transformation_type,
            &column,
            &params_str,
            FACTORY_PARAM_DELIMITER,
        )
        .map_err(|e| TransformGeneratorError::FactoryError(e.to_string()))
    }
}

fn pipeline_transformation_from_intent(
    intent: &MappingTransformIntent,
) -> Result<Transformation, TransformGeneratorError> {
    if intent.multi_source_columns.is_some() {
        return Err(TransformGeneratorError::MultipleSourcesNotSupported(
            intent.transformation_type.clone(),
        ));
    }
    Ok(Transformation {
        type_name: intent.transformation_type.parse().map_err(|_| {
            TransformGeneratorError::TransformationNotFound(intent.transformation_type.clone())
        })?,
        column: intent.source_column.clone(),
        description: format!(
            "Mapping: {} -> {}",
            intent.source_label, intent.target_field
        ),
        enabled: true,
        params: Some(intent.params.clone()),
        where_clause: intent.where_clause.clone(),
        validate: None,
        index: DEFAULT_TRANSFORMATION_INDEX,
        output_mode: pipeline_output_mode(&intent.output_mode),
    })
}

fn pipeline_output_mode(intent: &MappingOutputIntent) -> OutputMode {
    match intent {
        MappingOutputIntent::Replace => OutputMode::Replace,
        MappingOutputIntent::NewColumn => OutputMode::NewColumn,
        MappingOutputIntent::CustomColumn(column) => OutputMode::CustomColumn(column.clone()),
    }
}

fn polars_expr_from_intent(
    intent: &MappingTransformIntent,
    registry_transform: &ArcTransformation,
) -> Result<Expr, TransformGeneratorError> {
    if let Some(columns) = &intent.multi_source_columns {
        let separator = intent.params.get("separator").map_or("", String::as_str);
        let sources = columns.iter().map(|field| col(field.as_str())).collect::<Vec<_>>();
        return Ok(concat_str(sources, separator, true).alias(&intent.target_field));
    }
    let transformation = TransformGenerator::generate_transformation_from_intent(intent)?;
    let args = TransformationArgs {
        column: transformation.column.clone(),
        params: transformation.params.clone().unwrap_or_default(),
        where_clause: transformation.where_clause.clone(),
    };

    let expr = registry_transform
        .execute(&args)
        .map_err(|error| TransformGeneratorError::InvalidParameter(error.to_string()))?;

    if intent.target_field != transformation.column && !transformation.column.is_empty() {
        Ok(expr.alias(&intent.target_field))
    } else {
        Ok(expr)
    }
}

fn lookup_transformation<C: TransformationRegistryProvider + ?Sized>(
    catalog: &C,
    transformation_type: &str,
) -> Result<ArcTransformation, TransformGeneratorError> {
    let transformation = catalog
        .get_transformation(transformation_type)
        .map_err(|error| TransformGeneratorError::CatalogError(error.to_string()))?;

    transformation.ok_or_else(|| {
        TransformGeneratorError::TransformationNotFound(transformation_type.to_string())
    })
}
