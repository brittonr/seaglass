//! Service shell for column type conversions and related business logic.

#![allow(dead_code)]

use dioxus_radio::prelude::Radio;
use seaglass_display_model::column_type_logic;
use seaglass_types::pipeline::{OutputMode, Pipeline, Transformation};
use seaglass_viewmodel::display::node_identity_logic;
use std::collections::HashMap;

const PARAM_FORMAT: &str = "format";
const UI_TYPE_BOOLEAN: &str = "Boolean";
const UI_TYPE_DATE: &str = "Date";
const UI_TYPE_DATETIME: &str = "DateTime";
const UI_TYPE_DECIMAL: &str = "Decimal";
const UI_TYPE_INTEGER: &str = "Integer";
const UI_TYPE_TEXT: &str = "Text";
const TRANSFORMATION_TO_BOOLEAN: &str = "ToBoolean";
const TRANSFORMATION_TO_DATE: &str = "ToDate";
const TRANSFORMATION_TO_DATETIME: &str = "ToDateTime";
const TRANSFORMATION_TO_FLOAT: &str = "ToFloat";
const TRANSFORMATION_TO_INT: &str = "ToInt";
const TRANSFORMATION_TO_STRING: &str = "ToString";

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("Node not found: {0}")]
    NodeNotFound(String),

    #[error("Invalid conversion from {from} to {to}")]
    InvalidConversion { from: String, to: String },

    #[error("Command execution failed: {0}")]
    CommandFailed(String),

    #[error("Invalid type conversion intent: {0}")]
    InvalidIntent(String),

    #[error("Unsupported column type: {0}")]
    UnsupportedType(String),
}

struct ExecuteArgs<'a> {
    node_id: &'a str,
    node_idx: usize,
    column_name: &'a str,
    target_type: &'a str,
    transformation: Transformation,
    pipeline_radio: &'a mut Radio<Pipeline, crate::models::DataChannel>,
    command_history_radio:
        &'a mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
}

pub struct Request<'a> {
    pub node_id: &'a str,
    pub column_name: &'a str,
    pub target_type: &'a str,
    pub format: Option<&'a str>,
}

pub struct Handler;

impl Handler {
    pub fn apply_type_conversion(
        node_id: &str,
        column_name: &str,
        target_type: &str,
        pipeline_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
        command_history_radio: &mut Radio<
            crate::commands::CommandHistory,
            crate::models::DataChannel,
        >,
    ) -> Result<(), Error> {
        Self::apply_type_conversion_with_format(
            Request {
                node_id,
                column_name,
                target_type,
                format: None,
            },
            pipeline_radio,
            command_history_radio,
        )
    }

    pub fn apply_type_conversion_with_format(
        request: Request<'_>,
        pipeline_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
        command_history_radio: &mut Radio<
            crate::commands::CommandHistory,
            crate::models::DataChannel,
        >,
    ) -> Result<(), Error> {
        let Request {
            node_id,
            column_name,
            target_type,
            format,
        } = request;

        let node_idx = Self::find_node_index(pipeline_radio, node_id)?;
        let transformation =
            Self::create_type_conversion_transformation(column_name, target_type, format)?;

        Self::execute_type_conversion_command(ExecuteArgs {
            node_id,
            node_idx,
            column_name,
            target_type,
            transformation,
            pipeline_radio,
            command_history_radio,
        })?;

        Ok(())
    }

    pub fn get_valid_conversions(current_type: &str) -> Vec<&'static str> {
        column_type_logic::get_valid_conversions(current_type)
    }

    pub fn ui_type_to_transformation(ui_type: &str) -> Option<&'static str> {
        type_conversion_transformation_type(ui_type).ok()
    }

    pub fn is_valid_conversion(from_type: &str, to_type: &str) -> bool {
        column_type_logic::is_valid_conversion_simple(column_type_logic::ConversionPair {
            from_type,
            to_type,
        })
    }

    pub fn preview_type_conversion(
        column_values: &[String],
        target_type: &str,
    ) -> Result<column_type_logic::ConversionPreview, Error> {
        Self::preview_type_conversion_with_format(column_values, target_type, None)
    }

    pub fn preview_type_conversion_with_format(
        column_values: &[String],
        target_type: &str,
        format: Option<&str>,
    ) -> Result<column_type_logic::ConversionPreview, Error> {
        column_type_logic::preview_conversion_with_format(column_values, target_type, format)
            .map_err(|error| Error::CommandFailed(error.to_string()))
    }

    fn find_node_index(
        pipeline_radio: &Radio<Pipeline, crate::models::DataChannel>,
        node_id: &str,
    ) -> Result<usize, Error> {
        let state = pipeline_radio.read();
        node_identity_logic::resolve_node_index(node_identity_logic::NodeIndexResolutionRequest {
            nodes: &state.pipeline,
            node_id,
            captured_index: None,
        })
        .map_err(node_index_resolution_error)
    }

    fn create_type_conversion_transformation(
        column_name: &str,
        target_type: &str,
        format: Option<&str>,
    ) -> Result<Transformation, Error> {
        let intent = Self::create_type_conversion_intent(column_name, target_type, format)?;
        Self::transformation_from_type_conversion_intent(intent)
    }

    fn create_type_conversion_intent<'a>(
        column_name: &'a str,
        target_type: &'a str,
        format: Option<&'a str>,
    ) -> Result<column_type_logic::TypeConversionIntent<'a>, Error> {
        column_type_logic::type_conversion_intent_with_format(
            column_type_logic::TypeConversionSpec {
                column_name,
                target_type,
            },
            format,
        )
        .map_err(type_conversion_intent_error)
    }

    fn transformation_from_type_conversion_intent(
        intent: column_type_logic::TypeConversionIntent<'_>,
    ) -> Result<Transformation, Error> {
        let type_name = type_conversion_transformation_type(intent.target_type)?;
        let description = intent.compatibility_description();
        let mut transformation =
            Transformation::new(type_name, intent.column_name, &description)
                .with_output_mode(OutputMode::Replace);

        if let Some(format) = intent.format {
            let mut params = HashMap::new();
            params.insert(PARAM_FORMAT.to_string(), format.to_string());
            transformation = transformation.with_params(params);
        }

        Ok(transformation)
    }

    fn execute_type_conversion_command(args: ExecuteArgs<'_>) -> Result<(), Error> {
        let ExecuteArgs {
            node_id,
            node_idx,
            column_name,
            target_type,
            transformation,
            pipeline_radio,
            command_history_radio,
        } = args;
        let node_index = node_index_u64(node_idx)?;
        let timestamp = crate::time::command_timestamp();
        let command = Box::new(crate::commands::BatchCommand::new_at(
            format!("Convert column {column_name} to {target_type}"),
            vec![
                Box::new(crate::commands::AddTransformationCommand::new_at(
                    node_id.to_string(),
                    transformation,
                    timestamp,
                )),
                Box::new(crate::commands::ApplyTransformationsCommand::new_at(
                    node_index,
                    node_id.to_string(),
                    timestamp,
                    Box::new(seaglass_viewmodel::adapters::execution::RuntimeAdapter),
                )),
            ],
            timestamp,
        ));

        crate::commands::execute_command(command, pipeline_radio, command_history_radio)
            .map_err(|error| Error::CommandFailed(error.to_string()))
    }
}

fn node_index_resolution_error(error: node_identity_logic::NodeIndexResolutionError) -> Error {
    match error {
        node_identity_logic::NodeIndexResolutionError::MissingNode { node_id } => {
            Error::NodeNotFound(node_id)
        }
        node_identity_logic::NodeIndexResolutionError::EmptyNodeId => {
            Error::NodeNotFound(String::new())
        }
        other => Error::CommandFailed(
            crate::commands::CommandError::InvalidState(format!(
                "Node index resolution failed: {other}"
            ))
            .to_string(),
        ),
    }
}

fn type_conversion_intent_error(error: column_type_logic::ColumnTypeError) -> Error {
    match error {
        column_type_logic::ColumnTypeError::UnsupportedType(target_type) => {
            Error::UnsupportedType(target_type)
        }
        other => Error::InvalidIntent(format!("display intent failure: {other}")),
    }
}

fn type_conversion_transformation_type(target_type: &str) -> Result<&'static str, Error> {
    match target_type {
        UI_TYPE_BOOLEAN => Ok(TRANSFORMATION_TO_BOOLEAN),
        UI_TYPE_DATE => Ok(TRANSFORMATION_TO_DATE),
        UI_TYPE_DATETIME => Ok(TRANSFORMATION_TO_DATETIME),
        UI_TYPE_DECIMAL => Ok(TRANSFORMATION_TO_FLOAT),
        UI_TYPE_INTEGER => Ok(TRANSFORMATION_TO_INT),
        UI_TYPE_TEXT => Ok(TRANSFORMATION_TO_STRING),
        _ => Err(Error::UnsupportedType(target_type.to_string())),
    }
}

fn node_index_u64(node_index: usize) -> Result<u64, Error> {
    u64::try_from(node_index).map_err(|_| {
        Error::CommandFailed(
            crate::commands::CommandError::InvalidState(format!(
                "Node index {node_index} does not fit in u64",
            ))
            .to_string(),
        )
    })
}

#[cfg(test)]
mod tests {
    const COLUMN_NAME: &str = "created_at";
    const CUSTOM_FORMAT: &str = "%m/%d/%Y %H:%M";
    const DATETIME_TYPE: &str = "DateTime";
    const INTEGER_TYPE: &str = "Integer";
    const TEXT_TYPE: &str = "Text";
    const UNKNOWN_TYPE: &str = "unknown-type";

    #[test]
    fn ui_type_to_transformation_accepts_known_type() {
        let actual = super::Handler::ui_type_to_transformation(INTEGER_TYPE);

        assert!(actual.is_some());
    }

    #[test]
    fn ui_type_to_transformation_rejects_unknown_type() {
        let actual = super::Handler::ui_type_to_transformation(UNKNOWN_TYPE);

        assert!(actual.is_none());
    }

    #[test]
    fn valid_conversion_accepts_supported_pair() {
        assert!(super::Handler::is_valid_conversion(TEXT_TYPE, INTEGER_TYPE));
    }

    #[test]
    fn valid_conversion_rejects_identical_pair() {
        assert!(!super::Handler::is_valid_conversion(TEXT_TYPE, TEXT_TYPE));
    }

    #[test]
    fn type_conversion_adapter_builds_transformation_from_valid_intent() {
        let intent = seaglass_display_model::column_type_logic::TypeConversionIntent {
            column_name: COLUMN_NAME,
            target_type: DATETIME_TYPE,
            format: Some(CUSTOM_FORMAT),
        };

        let transformation = super::Handler::transformation_from_type_conversion_intent(intent)
            .expect("valid intent should adapt to a transformation");

        assert_eq!(transformation.type_name.as_str(), "ToDateTime");
        assert_eq!(transformation.column, COLUMN_NAME);
        assert_eq!(
            transformation.output_mode,
            seaglass_types::pipeline::OutputMode::Replace
        );
        assert_eq!(
            transformation
                .params
                .as_ref()
                .and_then(|params| params.get("format"))
                .map(String::as_str),
            Some(CUSTOM_FORMAT)
        );
    }

    #[test]
    fn type_conversion_adapter_rejects_invalid_intent_target() {
        let intent = seaglass_display_model::column_type_logic::TypeConversionIntent {
            column_name: COLUMN_NAME,
            target_type: UNKNOWN_TYPE,
            format: None,
        };

        let error = super::Handler::transformation_from_type_conversion_intent(intent)
            .expect_err("invalid adapter target should fail closed");

        assert!(matches!(error, super::Error::UnsupportedType(_)));
        assert!(error.to_string().contains(UNKNOWN_TYPE));
    }

    #[test]
    fn type_conversion_adapter_rejects_empty_column_intent() {
        let error = super::Handler::create_type_conversion_transformation("", INTEGER_TYPE, None)
            .expect_err("empty display intent should fail closed");

        assert!(matches!(error, super::Error::InvalidIntent(_)));
        assert!(error.to_string().contains("column_name"));
    }
}
