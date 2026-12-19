pub fn evaluate_keybindings_str<T: DeserializeOwned>(
    source: &str,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_str(ContractSource {
        source,
        contract: crate::contracts::KEYBINDINGS,
        type_name: "KeyBindings",
    })
}

pub fn evaluate_keybindings_file<T: DeserializeOwned>(
    path: &std::path::Path,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_file(ContractFile {
        path,
        contract: crate::contracts::KEYBINDINGS,
        type_name: "KeyBindings",
    })
}

pub fn evaluate_theme_str<T: DeserializeOwned>(
    source: &str,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_str(ContractSource {
        source,
        contract: crate::contracts::THEME,
        type_name: "ThemeConfig",
    })
}

pub fn evaluate_theme_file<T: DeserializeOwned>(
    path: &std::path::Path,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_file(ContractFile {
        path,
        contract: crate::contracts::THEME,
        type_name: "ThemeConfig",
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn evaluate_typed_str<T: DeserializeOwned>(
    request: ContractSource<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_with_contract(request).map_err(|error| {
        if !matches!(
            error,
            seaglass_nickel_eval::NickelError::Evaluation { .. }
                | seaglass_nickel_eval::NickelError::ContractViolation { .. }
        ) {
            return error;
        }
        error.with_diagnostic_context(typed_source_context(TypedSourceContextInput {
            type_name: request.type_name,
            source_label: SOURCE_LABEL_INLINE,
        }))
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn evaluate_typed_file<T: DeserializeOwned>(
    request: ContractFile<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_file_with_contract(request).map_err(|error| {
        if !matches!(
            error,
            seaglass_nickel_eval::NickelError::Evaluation { .. }
                | seaglass_nickel_eval::NickelError::ContractViolation { .. }
        ) {
            return error;
        }
        let source_label = request.path.display().to_string();
        error.with_diagnostic_context(typed_source_context(TypedSourceContextInput {
            type_name: request.type_name,
            source_label: &source_label,
        }))
    })
}
