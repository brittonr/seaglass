type EndpointSpec = seaglass_kernel::pipeline::config::ProviderEndpointSpec;
type EndpointCapability = seaglass_registry_model::ProviderHostCapability;
type ExecError = crate::executor::ExecutorError;
type ProviderReceipt = seaglass_registry_model::ExecutionReceipt;
type SinkPlan = crate::executor::planner::ExecutionSinkPlan;

pub(crate) fn ensure_plan_idempotency_invariants(
    require_idempotency: bool,
    idempotency_key: Option<&str>,
) -> Result<(), ExecError> {
    if require_idempotency && idempotency_key.is_none_or(|key| key.trim().is_empty()) {
        return Err(ExecError::BoundaryViolation(
            "provider sink plan requires a non-empty idempotency key".into(),
        ));
    }
    if idempotency_key.is_some_and(|key| key.trim().is_empty()) {
        return Err(ExecError::BoundaryViolation(
            "provider sink plan idempotency key must not be empty".into(),
        ));
    }
    Ok(())
}

pub(crate) fn validate_sink_plan_policy(plan: &SinkPlan) -> Result<(), ExecError> {
    debug_assert!(!plan.target.identity.is_empty());
    debug_assert!(!plan.redaction_fields.iter().any(String::is_empty));
    let is_format_supported = matches!(
        plan.format,
        seaglass_registry_model::SharedSinkFormat::Parquet
            | seaglass_registry_model::SharedSinkFormat::ArrowIpc
    );
    if plan.policy != crate::executor::planner::SinkPolicy::ProviderEndpoint || !is_format_supported
    {
        return Err(ExecError::BoundaryViolation(
            "provider sink plan does not authorize bounded Parquet or Arrow IPC publication".into(),
        ));
    }
    if plan.target.kind == seaglass_registry_model::SharedSinkTargetKind::LocalFile {
        let is_no_clobber_parquet = plan.format
            == seaglass_registry_model::SharedSinkFormat::Parquet
            && plan.write_mode == seaglass_registry_model::SharedSinkWriteMode::Create
            && !plan.allow_overwrite;
        if !is_no_clobber_parquet {
            return Err(ExecError::BoundaryViolation(
                "provider sink plan does not authorize no-clobber Parquet publication".into(),
            ));
        }
    }
    if plan.target.kind == seaglass_registry_model::SharedSinkTargetKind::ExternalProcess {
        let is_dry_run_overwrite = plan.write_mode
            == seaglass_registry_model::SharedSinkWriteMode::DryRun
            && plan.allow_overwrite;
        if plan.timeout_millis.is_none_or(|ms| ms == 0) || is_dry_run_overwrite {
            return Err(ExecError::BoundaryViolation(
                "external process sink plan violates timeout or dry-run boundary".into(),
            ));
        }
    }
    ensure_plan_idempotency_invariants(plan.require_idempotency, plan.idempotency_key.as_deref())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "queries dyn ProviderEndpointHost trait method at runtime"
    )
)]
pub(crate) fn select_sink_wire_format(
    plan: &SinkPlan,
    host: &EndpointCapability,
    endpoint: &EndpointSpec,
) -> seaglass_registry_model::DataPlaneFormat {
    match plan.format {
        seaglass_registry_model::SharedSinkFormat::ArrowIpc => {
            seaglass_registry_model::DataPlaneFormat::ArrowIpc
        }
        seaglass_registry_model::SharedSinkFormat::Parquet
            if plan.target.kind
                == seaglass_registry_model::SharedSinkTargetKind::ExternalProcess
                && host.0.preferred_data_plane_format(endpoint.provider())
                    == seaglass_registry_model::DataPlaneFormat::ArrowIpc =>
        {
            seaglass_registry_model::DataPlaneFormat::ArrowIpc
        }
        seaglass_registry_model::SharedSinkFormat::Parquet
        | seaglass_registry_model::SharedSinkFormat::Csv
        | seaglass_registry_model::SharedSinkFormat::Json
        | seaglass_registry_model::SharedSinkFormat::GeneratedXml
        | seaglass_registry_model::SharedSinkFormat::Xlsx
        | seaglass_registry_model::SharedSinkFormat::Xls
        | seaglass_registry_model::SharedSinkFormat::Binary
        | seaglass_registry_model::SharedSinkFormat::TableRows => {
            seaglass_registry_model::DataPlaneFormat::Parquet
        }
    }
}

pub(crate) fn validate_sink_declaration(
    endpoint: &seaglass_registry_model::EndpointMetadata,
    plan: &SinkPlan,
) -> Result<(), ExecError> {
    debug_assert!(!endpoint.name.is_empty());
    debug_assert!(!plan.target.identity.is_empty());
    if let Some(declaration) = endpoint.sink_declaration.as_ref() {
        seaglass_registry_model::validate_sink_mode_against_declaration(
            plan.write_mode,
            declaration,
        )
        .map_err(ExecError::BoundaryViolation)?;
        let needs_key = declaration.requires_idempotency_key
            && plan.write_mode != seaglass_registry_model::SharedSinkWriteMode::DryRun;
        let is_missing_key = !plan.require_idempotency
            || plan
                .idempotency_key
                .as_deref()
                .is_none_or(|key| key.trim().is_empty());
        if needs_key && is_missing_key {
            return Err(ExecError::BoundaryViolation(
                "provider sink declaration requires a non-empty idempotency key".into(),
            ));
        }
    } else if plan.target.kind == seaglass_registry_model::SharedSinkTargetKind::ExternalProcess {
        return Err(ExecError::BoundaryViolation(
            "external process sink endpoint must declare sink_declaration".into(),
        ));
    }
    Ok(())
}

pub(crate) fn verify_sink_receipt(
    receipt: ProviderReceipt,
    endpoint: &EndpointSpec,
    plan: &SinkPlan,
    params_hash: &blake3::Hash,
    input_hash: &str,
) -> Result<ProviderReceipt, super::first::ProviderSinkError> {
    debug_assert!(!input_hash.is_empty());
    debug_assert!(!endpoint.provider().is_empty());
    super::first::ensure_receipt_identity(
        &receipt,
        endpoint,
        seaglass_registry_model::ExecutionMode::SinkWrite,
        params_hash,
    )?;
    if receipt.input_data_hash.as_deref() != Some(input_hash) {
        return Err(ExecError::BoundaryViolation(
            "provider sink receipt does not bind submitted and published bytes".into(),
        )
        .into());
    }
    if receipt.status != seaglass_registry_model::ExecutionReceiptStatus::Succeeded {
        return Err(super::first::ProviderSinkError {
            error: ExecError::BoundaryViolation(
                "provider returned an unsuccessful endpoint receipt".into(),
            ),
            receipt: Some(Box::new(receipt)),
        });
    }
    if (plan.require_idempotency || plan.idempotency_key.is_some())
        && receipt.idempotency_key.as_deref() != plan.idempotency_key.as_deref()
    {
        return Err(super::first::ProviderSinkError {
            error: ExecError::BoundaryViolation(
                "provider sink receipt idempotency_key does not match execution sink plan".into(),
            ),
            receipt: Some(Box::new(receipt)),
        });
    }
    let output_hash = receipt.output_data_hash.as_deref();
    let is_hash_invalid = !output_hash.is_some_and(super::first::canonical_blake3_digest);
    let is_local_hash_mismatch = plan.target.kind
        == seaglass_registry_model::SharedSinkTargetKind::LocalFile
        && output_hash != Some(input_hash);
    if is_hash_invalid || is_local_hash_mismatch {
        return Err(ExecError::BoundaryViolation(
            "provider sink receipt does not bind submitted and published bytes".into(),
        )
        .into());
    }
    Ok(receipt)
}
