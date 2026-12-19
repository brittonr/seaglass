//! The named contract around exact JSON export, and the exported-shape fallback
//! for contracts that Nickel would otherwise apply to `not_exported` helper fields.

/// A caller's contract text and the name of the contract to apply from it.
pub(crate) struct NamedExportContract<'a> {
    pub(crate) contract: &'a str,
    pub(crate) type_name: &'a str,
}

/// Wrap `contract` so the named contract runs before Nickel serializes the value
/// to JSON, keeping exact integers.
pub(crate) fn named_export_contract(
    request: NamedExportContract<'_>,
) -> Result<String, radicle_nickel_eval::NickelError> {
    let NamedExportContract {
        contract,
        type_name,
    } = request;
    if contract.trim().is_empty() {
        return Err(radicle_nickel_eval::NickelError::InvalidRequest(
            "contract is empty".to_string(),
        ));
    }
    if type_name.trim().is_empty() {
        return Err(radicle_nickel_eval::NickelError::InvalidRequest(
            "contract type name is empty".to_string(),
        ));
    }
    debug_assert!(!contract.trim().is_empty());
    debug_assert!(!type_name.trim().is_empty());
    Ok(format!(
        "let __seaglass_original_contract__ = {contract} in \
         {{ {export_type} = fun _label value => std.serialize 'Json \
         (value | __seaglass_original_contract__.{type_name}) }}",
        export_type = crate::evaluator::EXPORT_TYPE,
    ))
}

fn is_extra_field_violation(error: &radicle_nickel_eval::NickelError) -> bool {
    matches!(
        error,
        radicle_nickel_eval::NickelError::ContractViolation { message, .. }
            if message.contains("extra field")
    )
}

const fn is_contract_violation(error: &radicle_nickel_eval::NickelError) -> bool {
    matches!(
        error,
        radicle_nickel_eval::NickelError::ContractViolation { .. }
    )
}

/// The wrapped contract text and import directories used for the first attempt.
pub(crate) struct ExportedShapeCheck<'a> {
    contract: &'a str,
    import_paths: &'a [std::path::PathBuf],
}

impl<'a> ExportedShapeCheck<'a> {
    pub(crate) const fn new(contract: &'a str, import_paths: &'a [std::path::PathBuf]) -> Self {
        Self {
            contract,
            import_paths,
        }
    }
}

/// Contracts describe exported data, but Nickel applies them to the raw record,
/// where `not_exported` helper fields (such as preset parameters) count as extra
/// fields of a closed contract. When that is the only reason the first attempt
/// failed, validate the exported shape instead.
///
/// Error precedence after an extra-field failure:
/// 1. The source does not evaluate on its own (for example a helper that was
///    declared but never defined). That error is the root cause and the
///    extra-field complaint was a side effect of it.
/// 2. The exported shape violates the contract. That violation cannot concern a
///    hidden field.
/// 3. Anything else keeps the first error, which points at the authored source.
pub(crate) fn retry_against_exported_shape(
    first: Result<String, radicle_nickel_eval::NickelError>,
    check: ExportedShapeCheck<'_>,
    export: impl FnOnce() -> Result<serde_json::Value, radicle_nickel_eval::NickelError>,
) -> Result<String, radicle_nickel_eval::NickelError> {
    let first_error = match first {
        Err(error) if is_extra_field_violation(&error) => error,
        other => return other,
    };
    debug_assert!(is_extra_field_violation(&first_error));
    let literal = crate::render::exact_nickel_literal(&export()?)?;
    debug_assert!(!literal.is_empty());
    let retried = radicle_nickel_eval::evaluate_with_contract_and_paths::<String>(
        radicle_nickel_eval::ContractSourceWithPaths {
            source: &literal,
            contract: check.contract,
            type_name: crate::evaluator::EXPORT_TYPE,
            import_paths: check.import_paths,
        },
    );
    match retried {
        Ok(serialized) => Ok(serialized),
        Err(error) if is_contract_violation(&error) => Err(error),
        Err(_) => Err(first_error),
    }
}
