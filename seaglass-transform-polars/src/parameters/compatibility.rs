//! Compatibility extension trait for transformation parameter validation.

use crate::registry::ParamValidationError;

type ParameterMap = std::collections::HashMap<String, String>;

/// Stable extension-method facade over the free-function validation core.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fat_trait,
        reason = "the stable compatibility trait preserves downstream extension methods while free functions own the validation implementation"
    )
)]
pub trait ParameterValidator {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_no_params(&self, params: &ParameterMap) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_required_param(
        &self,
        params: &ParameterMap,
        param_name: &str,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_required_param(params, param_name)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_required_numeric_param(
        &self,
        params: &ParameterMap,
        param_name: &str,
    ) -> Result<f64, ParamValidationError> {
        crate::parameters::validate_required_numeric_param(params, param_name)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_required_positive_integer_param(
        &self,
        params: &ParameterMap,
        param_name: &str,
    ) -> Result<u32, ParamValidationError> {
        crate::parameters::validate_required_positive_integer_param(params, param_name)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_required_integer_param(
        &self,
        params: &ParameterMap,
        param_name: &str,
    ) -> Result<i64, ParamValidationError> {
        crate::parameters::validate_required_integer_param(params, param_name)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_optional_numeric_param(
        &self,
        params: &ParameterMap,
        param_name: &str,
    ) -> Result<Option<f64>, ParamValidationError> {
        crate::parameters::validate_optional_numeric_param(params, param_name)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_optional_positive_integer_param(
        &self,
        params: &ParameterMap,
        param_name: &str,
    ) -> Result<Option<u32>, ParamValidationError> {
        crate::parameters::validate_optional_positive_integer_param(params, param_name)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_optional_integer_param(
        &self,
        params: &ParameterMap,
        param_name: &str,
    ) -> Result<Option<i64>, ParamValidationError> {
        crate::parameters::validate_optional_integer_param(params, param_name)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_numeric_param_non_zero(
        &self,
        params: &ParameterMap,
        param_name: &str,
    ) -> Result<f64, ParamValidationError> {
        crate::parameters::validate_numeric_param_non_zero(params, param_name)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_required_string_param(
        &self,
        params: &ParameterMap,
        param_name: &str,
    ) -> Result<String, ParamValidationError> {
        crate::parameters::validate_required_string_param(params, param_name)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_optional_string_param(
        &self,
        params: &ParameterMap,
        param_name: &str,
    ) -> Result<Option<String>, ParamValidationError> {
        crate::parameters::validate_optional_string_param(params, param_name)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_required_params(
        &self,
        params: &ParameterMap,
        param_names: &[&str],
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_required_params(params, param_names)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_enum_param(
        &self,
        params: &ParameterMap,
        param_name: &str,
        allowed_values: &[&str],
    ) -> Result<String, ParamValidationError> {
        crate::parameters::validate_enum_param(params, param_name, allowed_values)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the stable compatibility method delegates to the tested free-function core without adapter-specific behavior"
        )
    )]
    fn validate_regex_param(
        &self,
        params: &ParameterMap,
        param_name: &str,
    ) -> Result<String, ParamValidationError> {
        crate::parameters::validate_regex_param(params, param_name)
    }
}
