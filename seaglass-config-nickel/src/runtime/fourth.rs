pub fn evaluate_keybindings_str<T: DeserializeOwned>(source: &str) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_str(ContractSource {
        source,
        contract: crate::contracts::KEYBINDINGS,
        type_name: "KeyBindings",
    })
}

pub fn evaluate_keybindings_file<T: DeserializeOwned>(path: &std::path::Path) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_file(ContractFile {
        path,
        contract: crate::contracts::KEYBINDINGS,
        type_name: "KeyBindings",
    })
}

pub fn evaluate_theme_str<T: DeserializeOwned>(source: &str) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_str(ContractSource {
        source,
        contract: crate::contracts::THEME,
        type_name: "ThemeConfig",
    })
}

pub fn evaluate_theme_file<T: DeserializeOwned>(path: &std::path::Path) -> Result<T, seaglass_nickel_eval::NickelError> {
    evaluate_typed_file(ContractFile {
        path,
        contract: crate::contracts::THEME,
        type_name: "ThemeConfig",
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn evaluate_typed_str<T: DeserializeOwned>(request: ContractSource<'_>) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !request.source.trim().is_empty(),
        "source should not be empty"
    );
    debug_assert!(
        !request.contract.trim().is_empty(),
        "contract should not be empty"
    );
    debug_assert!(
        !request.type_name.trim().is_empty(),
        "type name should not be empty"
    );
    #[cfg(feature = "registry-contracts")]
    if request.type_name == "Pipeline" {
        return evaluate_pipeline_compatibility_str(request);
    }
    evaluate_with_contract(request).map_err(|error| {
        error.with_diagnostic_context(typed_source_context(TypedSourceContextInput {
            type_name: request.type_name,
            source_label: SOURCE_LABEL_INLINE,
        }))
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn evaluate_typed_file<T: DeserializeOwned>(request: ContractFile<'_>) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !request.path.as_os_str().is_empty(),
        "path should not be empty"
    );
    debug_assert!(
        !request.contract.trim().is_empty(),
        "contract should not be empty"
    );
    debug_assert!(
        !request.type_name.trim().is_empty(),
        "type name should not be empty"
    );
    #[cfg(feature = "registry-contracts")]
    if request.type_name == "Pipeline" {
        return evaluate_pipeline_compatibility_file(request);
    }
    let source_label = request.path.display().to_string();
    evaluate_file_with_contract(request).map_err(|error| {
        error.with_diagnostic_context(typed_source_context(TypedSourceContextInput {
            type_name: request.type_name,
            source_label: &source_label,
        }))
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn evaluate_typed_file_with_paths<T: DeserializeOwned>(
    request: ContractFileWithPaths<'_>,
) -> Result<T, seaglass_nickel_eval::NickelError> {
    debug_assert!(
        !request.path.as_os_str().is_empty(),
        "path should not be empty"
    );
    debug_assert!(
        !request.contract.trim().is_empty(),
        "contract should not be empty"
    );
    debug_assert!(
        !request.type_name.trim().is_empty(),
        "type name should not be empty"
    );
    #[cfg(feature = "registry-contracts")]
    if request.type_name == "Pipeline" {
        return evaluate_pipeline_compatibility_file_with_paths(request);
    }
    let source_label = request.path.display().to_string();
    evaluate_file_with_contract_and_paths(request).map_err(|error| {
        error.with_diagnostic_context(typed_source_context(TypedSourceContextInput {
            type_name: request.type_name,
            source_label: &source_label,
        }))
    })
}
