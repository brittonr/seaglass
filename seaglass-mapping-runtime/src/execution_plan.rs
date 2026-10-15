//! Backend-neutral mapping execution planning.
//!
//! Functional core: converts mapping documents into semantic runtime facts without
//! backend execution, transformation registry, or file-system access.

use seaglass_mapping_core::{MappingPlanError, MappingTransformIntent, MappingTransformPlanner};
use seaglass_types::mapping_schema::{MappingDocument, ValidationConfig};

#[derive(Debug, Clone)]
pub struct MappingExecutionPlan {
    transform_intents: Vec<MappingTransformIntent>,
    target_fields: Vec<String>,
    validation: Option<ValidationConfig>,
}

impl MappingExecutionPlan {
    pub fn transform_intents(&self) -> &[MappingTransformIntent] {
        &self.transform_intents
    }

    pub fn target_fields(&self) -> &[String] {
        &self.target_fields
    }

    pub fn validation(&self) -> Option<&ValidationConfig> {
        self.validation.as_ref()
    }
}

pub struct MappingExecutionPlanner;

impl MappingExecutionPlanner {
    pub fn plan_document(
        document: &MappingDocument,
    ) -> Result<MappingExecutionPlan, MappingPlanError> {
        plan_document(document)
    }
}

fn plan_document(document: &MappingDocument) -> Result<MappingExecutionPlan, MappingPlanError> {
    let mut transform_intents = Vec::with_capacity(document.mappings.len());
    let mut target_fields = Vec::with_capacity(document.mappings.len());

    for mapping in &document.mappings {
        let intent = MappingTransformPlanner::intent_from_mapping(mapping)?;
        target_fields.push(intent.target_field.clone());
        transform_intents.push(intent);
    }

    Ok(MappingExecutionPlan {
        transform_intents,
        target_fields,
        validation: document.validation.clone(),
    })
}
