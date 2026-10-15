//! JSON parameter validation utilities for transformations.

use crate::errors::ParamValidationError;
use serde::de::DeserializeOwned;
use std::collections::HashMap;

/// Validate JSON parameters in transformation parameter maps.
pub trait JsonParamValidator {
    fn validate_json_array<T: DeserializeOwned>(
        &self,
        param_name: &str,
    ) -> Result<Vec<T>, ParamValidationError>;

    fn validate_optional_json_array<T: DeserializeOwned>(
        &self,
        param_name: &str,
    ) -> Result<Option<Vec<T>>, ParamValidationError>;

    fn validate_json_object<T: DeserializeOwned>(
        &self,
        param_name: &str,
    ) -> Result<T, ParamValidationError>;

    fn validate_optional_json_object<T: DeserializeOwned>(
        &self,
        param_name: &str,
    ) -> Result<Option<T>, ParamValidationError>;
}

impl JsonParamValidator for HashMap<String, String> {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "trait methods and Serde deserialization are not const on the pinned compiler"
        )
    )]
    fn validate_json_array<T: DeserializeOwned>(
        &self,
        param_name: &str,
    ) -> Result<Vec<T>, ParamValidationError> {
        match self.get(param_name) {
            Some(json_str) => serde_json::from_str::<Vec<T>>(json_str).map_err(|_| {
                ParamValidationError::InvalidParameter {
                    parameter: param_name.to_string(),
                    message: "must be a valid JSON array".to_string(),
                }
            }),
            None => Err(ParamValidationError::MissingParameter(
                param_name.to_string(),
            )),
        }
    }

    fn validate_optional_json_array<T: DeserializeOwned>(
        &self,
        param_name: &str,
    ) -> Result<Option<Vec<T>>, ParamValidationError> {
        match self.get(param_name) {
            Some(json_str) if !json_str.trim().is_empty() => {
                let result = serde_json::from_str::<Vec<T>>(json_str).map_err(|_| {
                    ParamValidationError::InvalidParameter {
                        parameter: param_name.to_string(),
                        message: format!(
                            "must be a valid JSON array of {}",
                            std::any::type_name::<T>()
                        ),
                    }
                })?;
                Ok(Some(result))
            }
            Some(_) | None => Ok(None),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "trait methods and Serde deserialization are not const on the pinned compiler"
        )
    )]
    fn validate_json_object<T: DeserializeOwned>(
        &self,
        param_name: &str,
    ) -> Result<T, ParamValidationError> {
        match self.get(param_name) {
            Some(json_str) => serde_json::from_str::<T>(json_str).map_err(|_| {
                ParamValidationError::InvalidParameter {
                    parameter: param_name.to_string(),
                    message: "must be a valid JSON object".to_string(),
                }
            }),
            None => Err(ParamValidationError::MissingParameter(
                param_name.to_string(),
            )),
        }
    }

    fn validate_optional_json_object<T: DeserializeOwned>(
        &self,
        param_name: &str,
    ) -> Result<Option<T>, ParamValidationError> {
        match self.get(param_name) {
            Some(json_str) if !json_str.trim().is_empty() => {
                let result = serde_json::from_str::<T>(json_str).map_err(|_| {
                    ParamValidationError::InvalidParameter {
                        parameter: param_name.to_string(),
                        message: format!(
                            "must be a valid JSON object of type {}",
                            std::any::type_name::<T>()
                        ),
                    }
                })?;
                Ok(Some(result))
            }
            Some(_) | None => Ok(None),
        }
    }
}
