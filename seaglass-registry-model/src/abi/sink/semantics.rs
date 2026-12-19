// Sink attempt facts retain lifecycle authority after extraction review.
// r[verify seaglass.effect_attempt_extraction.alignment]
// r[verify seaglass.effect_attempt_extraction.alignment.scenario.lossless]
// r[verify seaglass.effect_attempt_extraction.alignment.scenario.lossy]
// r[impl seaglass.effect_attempt_extraction.boundary]
// r[verify seaglass.effect_attempt_extraction.boundary.scenario.settle]
// r[verify seaglass.effect_attempt_extraction.boundary.scenario.unknown]
// r[verify seaglass.effect_attempt_extraction.pilot]
// r[verify seaglass.effect_attempt_extraction.pilot.scenario.accepted]
// r[verify seaglass.effect_attempt_extraction.pilot.scenario.rejected]
// r[verify seaglass.effect_attempt_extraction.publication]
// r[verify seaglass.effect_attempt_extraction.publication.scenario.blocked]
// r[verify seaglass.effect_attempt_extraction.publication.scenario.non-claim]

// PluginSinkWriteMode, PluginSinkDeclaration, SharedSinkTargetKind, SharedSinkFormat,
// SharedSinkWriteMode, SharedSinkTargetFacts, SharedSinkBoundsFacts, and SharedSinkPolicyFacts
// are canonically defined in `seaglass-process-port-wire` and re-exported through `crate::abi`.

/// Sink declaration validation diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSinkDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Sink declaration validation result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSinkValidation {
    pub admitted: bool,
    pub diagnostics: Vec<PluginSinkDiagnostic>,
}

/// Sink attempt kind for receipt correlation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginSinkAttemptKind {
    DryRun,
    Commit,
    Retry,
    Rollback,
    Final,
}

/// Sink attempt outcome for receipt correlation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginSinkAttemptOutcome {
    Accepted,
    Denied,
    Succeeded,
    Failed,
    RolledBack,
}

/// Input facts for one sink receipt correlation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginSinkReceiptFacts<'a> {
    pub run_id: &'a str,
    pub attempt_id: &'a str,
    pub parent_attempt_id: Option<&'a str>,
    pub idempotency_key: Option<&'a str>,
    pub kind: PluginSinkAttemptKind,
    pub outcome: PluginSinkAttemptOutcome,
    pub payload_identity: Option<&'a str>,
}

/// Redaction-safe sink receipt correlation record.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSinkReceiptCorrelation {
    pub run_id: String,
    pub attempt_id: String,
    pub parent_attempt_id: Option<String>,
    pub idempotency_key: Option<String>,
    pub kind: PluginSinkAttemptKind,
    pub outcome: PluginSinkAttemptOutcome,
    pub payload_identity: Option<String>,
}

/// Shared denial classes used before adapter-specific sink diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SharedSinkDenialClass {
    MissingTargetIdentity,
    MissingAuthority,
    RawAuthorityMaterial,
    UnsupportedFormat,
    UnsupportedWriteMode,
    OverwriteDenied,
    IdempotencyRequired,
    RetryRequiresIdempotency,
    TimeoutRequired,
    TransactionRequired,
    SchemaRequired,
    BoundsRequired,
}

/// Deterministic policy decision with shared denial class plus adapter-local context.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SharedSinkPolicyDecision {
    pub admitted: bool,
    pub denial_class: Option<SharedSinkDenialClass>,
    pub diagnostic: Option<String>,
}

/// Input facts for receipt validation. `status_was_explicit` is supplied by the
/// decoder/checker because serde defaults intentionally cannot prove that field
/// presence after deserialization.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SinkWriteReceiptValidationInput<'a> {
    pub receipt: &'a ExecutionReceipt,
    pub declaration: &'a PluginSinkDeclaration,
    pub policy: &'a SharedSinkPolicyFacts,
    pub status_was_explicit: bool,
}

/// Fail-closed sink-write receipt validation classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SinkWriteReceiptViolationKind {
    MissingExplicitStatus,
    WrongExecutionMode,
    MissingEndpointIdentity,
    MissingArtifactIdentity,
    MissingFailureDiagnostics,
    MissingRequiredIdempotency,
    MissingTransactionRef,
    RawAuthorityMaterial,
    InvalidDeclaration,
    InvalidPolicy,
}

/// One sink-write receipt validation diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SinkWriteReceiptViolation {
    pub kind: SinkWriteReceiptViolationKind,
    pub message: String,
}

/// Result of validating one sink-write receipt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SinkWriteReceiptValidation {
    pub accepted: bool,
    pub violations: Vec<SinkWriteReceiptViolation>,
}

/// Validate sink transaction/idempotency semantics before sink authority is admitted.
pub fn validate_plugin_sink_declaration(
    declaration: &PluginSinkDeclaration,
) -> PluginSinkValidation {
    let mut diagnostics = Vec::new();
    if declaration.mode == PluginSinkWriteMode::Unsupported {
        diagnostics.push(sink_diagnostic(
            "plugin_sink_unsupported_mode",
            "sink write mode is unsupported",
            "choose a supported write mode or deny sink authority",
        ));
    }
    if declaration.mode == PluginSinkWriteMode::DryRunOnly && !declaration.supports_dry_run {
        diagnostics.push(sink_diagnostic(
            "plugin_sink_dry_run_missing",
            "dry-run-only sink declaration does not support dry-run",
            "declare dry-run support before admission",
        ));
    }
    if mode_requires_idempotency_key(declaration.mode)
        && (!declaration.requires_idempotency_key || declaration.idempotency_key_scope.is_none())
    {
        diagnostics.push(sink_diagnostic(
            "plugin_sink_idempotency_missing",
            "sink declaration requires a scoped idempotency key",
            "provide idempotency key scope before admission",
        ));
    }
    if declaration.supports_retry && !declaration.requires_idempotency_key {
        diagnostics.push(sink_diagnostic(
            "plugin_sink_retry_ambiguous",
            "sink retries without idempotency are ambiguous",
            "require idempotency keys before retrying sink writes",
        ));
    }
    if declaration.mode == PluginSinkWriteMode::TransactionalCommit
        && !declaration.supports_transactional_commit
    {
        diagnostics.push(sink_diagnostic(
            "plugin_sink_commit_missing",
            "transactional-commit mode does not declare commit support",
            "declare commit support or use a different sink mode",
        ));
    }
    if declaration.mode == PluginSinkWriteMode::CompensatingRollback
        && !declaration.supports_rollback
    {
        diagnostics.push(sink_diagnostic(
            "plugin_sink_rollback_missing",
            "compensating-rollback mode does not declare rollback support",
            "declare rollback behavior or deny compensating rollback claims",
        ));
    }
    if declaration.supports_rollback
        && !declaration.supports_retry
        && !declaration.supports_transactional_commit
    {
        diagnostics.push(sink_diagnostic(
            "plugin_sink_rollback_ambiguous",
            "rollback support is declared without retry or commit semantics",
            "correlate rollback with retry or commit semantics before admission",
        ));
    }
    PluginSinkValidation {
        admitted: diagnostics.is_empty(),
        diagnostics,
    }
}

/// Build redaction-safe receipt correlation for dry-run, commit, retry, rollback, and final attempts.
pub fn build_plugin_sink_receipt_correlation(
    declaration: &PluginSinkDeclaration,
    facts: PluginSinkReceiptFacts<'_>,
) -> Result<PluginSinkReceiptCorrelation, PluginSinkDiagnostic> {
    let validation = validate_plugin_sink_declaration(declaration);
    if let Some(diagnostic) = validation.diagnostics.first() {
        return Err(diagnostic.clone());
    }
    if facts.run_id.trim().is_empty() || facts.attempt_id.trim().is_empty() {
        return Err(sink_diagnostic(
            "plugin_sink_receipt_identity_missing",
            "sink receipt correlation requires run and attempt identities",
            "provide stable run and attempt IDs before emitting sink receipts",
        ));
    }
    if mode_requires_idempotency_key(declaration.mode) && facts.idempotency_key.is_none() {
        return Err(sink_diagnostic(
            "plugin_sink_receipt_idempotency_missing",
            "sink receipt is missing required idempotency key",
            "include the scoped idempotency key in receipt correlation",
        ));
    }
    Ok(PluginSinkReceiptCorrelation {
        run_id: redaction_safe_observability_label(facts.run_id),
        attempt_id: redaction_safe_observability_label(facts.attempt_id),
        parent_attempt_id: facts
            .parent_attempt_id
            .map(redaction_safe_observability_label),
        idempotency_key: facts
            .idempotency_key
            .map(redaction_safe_observability_label),
        kind: facts.kind,
        outcome: facts.outcome,
        payload_identity: facts
            .payload_identity
            .map(|payload| redact_plugin_sensitive_value(payload).value),
    })
}

/// Built-in dry-run declaration for memory or preview-only sinks.
pub fn dry_run_plugin_sink_declaration() -> PluginSinkDeclaration {
    PluginSinkDeclaration {
        mode: PluginSinkWriteMode::DryRunOnly,
        supports_dry_run: true,
        requires_idempotency_key: false,
        supports_retry: false,
        supports_transactional_commit: false,
        supports_rollback: false,
        idempotency_key_scope: None,
    }
}

/// Built-in create/overwrite declaration for local file or object sinks.
pub fn create_overwrite_plugin_sink_declaration() -> PluginSinkDeclaration {
    PluginSinkDeclaration {
        mode: PluginSinkWriteMode::CreateOrOverwrite,
        supports_dry_run: true,
        requires_idempotency_key: false,
        supports_retry: false,
        supports_transactional_commit: false,
        supports_rollback: false,
        idempotency_key_scope: None,
    }
}

/// Built-in append declaration with scoped idempotency.
pub fn append_idempotent_plugin_sink_declaration(scope: &str) -> PluginSinkDeclaration {
    PluginSinkDeclaration {
        mode: PluginSinkWriteMode::AppendWithIdempotencyKey,
        supports_dry_run: true,
        requires_idempotency_key: true,
        supports_retry: true,
        supports_transactional_commit: false,
        supports_rollback: false,
        idempotency_key_scope: Some(scope.to_string()),
    }
}

/// Built-in transactional declaration for database-style sinks.
pub fn transactional_plugin_sink_declaration(scope: &str) -> PluginSinkDeclaration {
    PluginSinkDeclaration {
        mode: PluginSinkWriteMode::TransactionalCommit,
        supports_dry_run: true,
        requires_idempotency_key: false,
        supports_retry: false,
        supports_transactional_commit: true,
        supports_rollback: false,
        idempotency_key_scope: Some(scope.to_string()),
    }
}

/// Built-in idempotent-upsert declaration for overwrite/create object sinks.
pub fn idempotent_upsert_plugin_sink_declaration(scope: &str) -> PluginSinkDeclaration {
    PluginSinkDeclaration {
        mode: PluginSinkWriteMode::IdempotentUpsert,
        supports_dry_run: true,
        requires_idempotency_key: true,
        supports_retry: true,
        supports_transactional_commit: false,
        supports_rollback: false,
        idempotency_key_scope: Some(scope.to_string()),
    }
}

/// Evaluate shared sink policy facts without touching adapter or filesystem state.
pub fn evaluate_shared_sink_policy(facts: &SharedSinkPolicyFacts) -> SharedSinkPolicyDecision {
    if facts.target.identity.trim().is_empty() {
        return denied(
            SharedSinkDenialClass::MissingTargetIdentity,
            "sink target identity is required",
        );
    }
    if authority_required(facts.target.kind) && facts.target.authority_ref.is_none() {
        return denied(
            SharedSinkDenialClass::MissingAuthority,
            "sink authority reference is required",
        );
    }
    if raw_authority_material(facts.target.identity.as_str())
        || facts
            .target
            .authority_ref
            .as_deref()
            .is_some_and(raw_authority_material)
    {
        return denied(
            SharedSinkDenialClass::RawAuthorityMaterial,
            "sink target or authority contains raw authority material",
        );
    }
    if !target_supports_format(facts.target.kind, facts.format) {
        return denied(
            SharedSinkDenialClass::UnsupportedFormat,
            "sink target does not support requested format",
        );
    }
    if !target_supports_write_mode(facts.target.kind, facts.write_mode) {
        return denied(
            SharedSinkDenialClass::UnsupportedWriteMode,
            "sink target does not support requested write mode",
        );
    }
    if facts.write_mode == SharedSinkWriteMode::Overwrite && !facts.allow_overwrite {
        return denied(
            SharedSinkDenialClass::OverwriteDenied,
            "overwrite write mode requires allow_overwrite",
        );
    }
    if facts.require_idempotency && facts.idempotency_key.is_none() {
        return denied(
            SharedSinkDenialClass::IdempotencyRequired,
            "sink policy requires an idempotency key",
        );
    }
    if facts.supports_retry && facts.idempotency_key.is_none() {
        return denied(
            SharedSinkDenialClass::RetryRequiresIdempotency,
            "retry-capable sink policies require idempotency",
        );
    }
    if network_timeout_required(facts.target.kind) && facts.timeout_millis.is_none() {
        return denied(
            SharedSinkDenialClass::TimeoutRequired,
            "network sink policies require explicit timeout facts",
        );
    }
    if transaction_required(facts.target.kind, facts.write_mode) && facts.transaction_ref.is_none()
    {
        return denied(
            SharedSinkDenialClass::TransactionRequired,
            "database sink policy requires transaction reference facts",
        );
    }
    if schema_required(facts.target.kind) && facts.accepted_schema_columns.is_empty() {
        return denied(
            SharedSinkDenialClass::SchemaRequired,
            "sink policy requires accepted schema columns",
        );
    }
    if bounds_required(facts.target.kind)
        && facts.bounds.max_rows.is_none()
        && facts.bounds.max_bytes.is_none()
    {
        return denied(
            SharedSinkDenialClass::BoundsRequired,
            "sink policy requires row or byte bounds",
        );
    }
    SharedSinkPolicyDecision {
        admitted: true,
        denial_class: None,
        diagnostic: None,
    }
}

/// Validate a sink-write receipt against declaration, policy, and redaction facts.
pub fn validate_sink_write_receipt(
    input: SinkWriteReceiptValidationInput<'_>,
) -> SinkWriteReceiptValidation {
    let mut violations = Vec::new();
    push_if(
        &mut violations,
        !input.status_was_explicit,
        SinkWriteReceiptViolationKind::MissingExplicitStatus,
        "sink receipt status must be explicitly present",
    );
    push_if(
        &mut violations,
        input.receipt.mode != ExecutionMode::SinkWrite,
        SinkWriteReceiptViolationKind::WrongExecutionMode,
        "sink receipt must use sink_write execution mode",
    );
    push_if(
        &mut violations,
        missing_text(input.receipt.endpoint_ref.as_deref()),
        SinkWriteReceiptViolationKind::MissingEndpointIdentity,
        "sink receipt endpoint identity is required",
    );
    push_if(
        &mut violations,
        missing_text(input.receipt.output_data_hash.as_deref()),
        SinkWriteReceiptViolationKind::MissingArtifactIdentity,
        "sink receipt output artifact hash is required",
    );
    push_if(
        &mut violations,
        matches!(
            input.receipt.status,
            ExecutionReceiptStatus::Failed | ExecutionReceiptStatus::Denied
        ) && input.receipt.diagnostics.is_empty(),
        SinkWriteReceiptViolationKind::MissingFailureDiagnostics,
        "failed or denied sink receipts require diagnostics",
    );
    push_if(
        &mut violations,
        receipt_requires_idempotency(input.declaration, input.policy)
            && input.receipt.idempotency_key.is_none(),
        SinkWriteReceiptViolationKind::MissingRequiredIdempotency,
        "sink receipt is missing required idempotency key",
    );
    push_if(
        &mut violations,
        receipt_requires_transaction(input.declaration, input.policy)
            && input.receipt.transaction_ref.is_none(),
        SinkWriteReceiptViolationKind::MissingTransactionRef,
        "sink receipt is missing required transaction reference",
    );
    push_if(
        &mut violations,
        receipt_has_raw_authority_material(input.receipt),
        SinkWriteReceiptViolationKind::RawAuthorityMaterial,
        "sink receipt contains raw authority material",
    );
    push_if(
        &mut violations,
        !validate_plugin_sink_declaration(input.declaration).admitted,
        SinkWriteReceiptViolationKind::InvalidDeclaration,
        "sink declaration is not admitted",
    );
    push_if(
        &mut violations,
        !evaluate_shared_sink_policy(input.policy).admitted,
        SinkWriteReceiptViolationKind::InvalidPolicy,
        "sink policy is not admitted",
    );
    SinkWriteReceiptValidation {
        accepted: violations.is_empty(),
        violations,
    }
}

fn denied(class: SharedSinkDenialClass, diagnostic: &str) -> SharedSinkPolicyDecision {
    SharedSinkPolicyDecision {
        admitted: false,
        denial_class: Some(class),
        diagnostic: Some(diagnostic.to_string()),
    }
}

fn authority_required(kind: SharedSinkTargetKind) -> bool {
    !matches!(kind, SharedSinkTargetKind::Memory)
}

fn network_timeout_required(kind: SharedSinkTargetKind) -> bool {
    matches!(
        kind,
        SharedSinkTargetKind::S3ObjectStore
            | SharedSinkTargetKind::HttpWebhook
            | SharedSinkTargetKind::Postgres
            | SharedSinkTargetKind::MySql
            | SharedSinkTargetKind::ExternalProcess
    )
}

const fn transaction_required(kind: SharedSinkTargetKind, mode: SharedSinkWriteMode) -> bool {
    (matches!(
        kind,
        SharedSinkTargetKind::Postgres | SharedSinkTargetKind::LocalDuckDb
    ) && matches!(
        mode,
        SharedSinkWriteMode::TransactionalCommit | SharedSinkWriteMode::Upsert
    )) || (matches!(kind, SharedSinkTargetKind::ExternalProcess)
        && matches!(mode, SharedSinkWriteMode::TransactionalCommit))
}

fn schema_required(kind: SharedSinkTargetKind) -> bool {
    matches!(
        kind,
        SharedSinkTargetKind::LocalDuckDb
            | SharedSinkTargetKind::LocalSqlite
            | SharedSinkTargetKind::Postgres
            | SharedSinkTargetKind::MySql
    )
}

fn bounds_required(kind: SharedSinkTargetKind) -> bool {
    !matches!(kind, SharedSinkTargetKind::Memory)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new sink targets must fail compilation until supported wire formats are defined"
    )
)]
const fn target_supports_format(kind: SharedSinkTargetKind, format: SharedSinkFormat) -> bool {
    match kind {
        SharedSinkTargetKind::Memory => true,
        SharedSinkTargetKind::NativeFile => matches!(
            format,
            SharedSinkFormat::Csv
                | SharedSinkFormat::Parquet
                | SharedSinkFormat::Json
                | SharedSinkFormat::GeneratedXml
                | SharedSinkFormat::Xlsx
                | SharedSinkFormat::Xls
                | SharedSinkFormat::ArrowIpc
        ),
        SharedSinkTargetKind::StreamingFile => matches!(
            format,
            SharedSinkFormat::Csv
                | SharedSinkFormat::Parquet
                | SharedSinkFormat::Json
                | SharedSinkFormat::GeneratedXml
                | SharedSinkFormat::Xlsx
        ),
        SharedSinkTargetKind::LocalFile => matches!(
            format,
            SharedSinkFormat::ArrowIpc | SharedSinkFormat::Parquet
        ),
        SharedSinkTargetKind::LocalDuckDb => matches!(
            format,
            SharedSinkFormat::TableRows | SharedSinkFormat::ArrowIpc | SharedSinkFormat::Parquet
        ),
        SharedSinkTargetKind::LocalSqlite => matches!(format, SharedSinkFormat::Parquet),
        SharedSinkTargetKind::S3ObjectStore => matches!(
            format,
            SharedSinkFormat::ArrowIpc | SharedSinkFormat::Parquet | SharedSinkFormat::Binary
        ),
        SharedSinkTargetKind::HttpWebhook => matches!(format, SharedSinkFormat::Json),
        SharedSinkTargetKind::Postgres => matches!(format, SharedSinkFormat::TableRows),
        SharedSinkTargetKind::MySql => matches!(format, SharedSinkFormat::Parquet),
        SharedSinkTargetKind::ExternalProcess => matches!(
            format,
            SharedSinkFormat::Parquet | SharedSinkFormat::ArrowIpc | SharedSinkFormat::Json
        ),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new sink targets must fail compilation until supported write modes are defined"
    )
)]
const fn target_supports_write_mode(kind: SharedSinkTargetKind, mode: SharedSinkWriteMode) -> bool {
    match kind {
        SharedSinkTargetKind::Memory => matches!(mode, SharedSinkWriteMode::DryRun),
        SharedSinkTargetKind::NativeFile
        | SharedSinkTargetKind::StreamingFile
        | SharedSinkTargetKind::LocalFile => {
            matches!(
                mode,
                SharedSinkWriteMode::Create | SharedSinkWriteMode::Overwrite
            )
        }
        SharedSinkTargetKind::LocalDuckDb => matches!(
            mode,
            SharedSinkWriteMode::Append
                | SharedSinkWriteMode::Overwrite
                | SharedSinkWriteMode::TransactionalCommit
        ),
        SharedSinkTargetKind::LocalSqlite => matches!(
            mode,
            SharedSinkWriteMode::Create
                | SharedSinkWriteMode::Overwrite
                | SharedSinkWriteMode::Append
        ),
        SharedSinkTargetKind::Postgres => matches!(
            mode,
            SharedSinkWriteMode::Append
                | SharedSinkWriteMode::Upsert
                | SharedSinkWriteMode::TransactionalCommit
        ),
        SharedSinkTargetKind::MySql => matches!(
            mode,
            SharedSinkWriteMode::Create
                | SharedSinkWriteMode::Overwrite
                | SharedSinkWriteMode::Append
        ),
        SharedSinkTargetKind::S3ObjectStore => matches!(
            mode,
            SharedSinkWriteMode::Create | SharedSinkWriteMode::Overwrite
        ),
        SharedSinkTargetKind::HttpWebhook => matches!(mode, SharedSinkWriteMode::Append),
        SharedSinkTargetKind::ExternalProcess => matches!(
            mode,
            SharedSinkWriteMode::DryRun
                | SharedSinkWriteMode::Create
                | SharedSinkWriteMode::Overwrite
                | SharedSinkWriteMode::Append
                | SharedSinkWriteMode::Upsert
                | SharedSinkWriteMode::TransactionalCommit
        ),
    }
}

/// Check that a planned sink write mode is authorized by the endpoint's declared sink semantics.
pub fn validate_sink_mode_against_declaration(
    mode: SharedSinkWriteMode,
    declaration: &PluginSinkDeclaration,
) -> Result<(), String> {
    let validation = validate_plugin_sink_declaration(declaration);
    if !validation.admitted {
        return Err("sink endpoint declaration is invalid".to_string());
    }
    if mode == SharedSinkWriteMode::DryRun {
        return if declaration.supports_dry_run {
            Ok(())
        } else {
            Err("sink endpoint declaration does not authorize dry_run mode".to_string())
        };
    }
    let allowed = match declaration.mode {
        PluginSinkWriteMode::DryRunOnly => false,
        PluginSinkWriteMode::CreateOrOverwrite => {
            matches!(
                mode,
                SharedSinkWriteMode::Create | SharedSinkWriteMode::Overwrite
            )
        }
        PluginSinkWriteMode::IdempotentUpsert => mode == SharedSinkWriteMode::Upsert,
        PluginSinkWriteMode::AppendWithIdempotencyKey => mode == SharedSinkWriteMode::Append,
        PluginSinkWriteMode::TransactionalCommit => {
            mode == SharedSinkWriteMode::TransactionalCommit
        }
        PluginSinkWriteMode::CompensatingRollback => matches!(
            mode,
            SharedSinkWriteMode::Create
                | SharedSinkWriteMode::Overwrite
                | SharedSinkWriteMode::Append
                | SharedSinkWriteMode::Upsert
        ),
        PluginSinkWriteMode::Unsupported => false,
    };
    if allowed {
        Ok(())
    } else {
        Err("planned sink write_mode conflicts with endpoint sink_declaration".to_string())
    }
}

fn receipt_requires_idempotency(
    declaration: &PluginSinkDeclaration,
    policy: &SharedSinkPolicyFacts,
) -> bool {
    mode_requires_idempotency_key(declaration.mode) || policy.require_idempotency
}

fn receipt_requires_transaction(
    declaration: &PluginSinkDeclaration,
    policy: &SharedSinkPolicyFacts,
) -> bool {
    declaration.supports_transactional_commit || policy.transaction_ref.is_some()
}

fn receipt_has_raw_authority_material(receipt: &ExecutionReceipt) -> bool {
    receipt
        .endpoint_ref
        .as_deref()
        .is_some_and(raw_authority_material)
        || receipt
            .credential_ref_hash
            .as_deref()
            .is_some_and(raw_authority_material)
        || receipt
            .idempotency_key
            .as_deref()
            .is_some_and(raw_authority_material)
        || receipt
            .transaction_ref
            .as_deref()
            .is_some_and(raw_authority_material)
}

fn raw_authority_material(value: &str) -> bool {
    !matches!(
        classify_plugin_sensitive_value(value),
        PluginSensitiveValueClass::Safe
    ) && !value.starts_with("redacted:")
}

fn missing_text(value: Option<&str>) -> bool {
    value.is_none_or(|value| value.trim().is_empty())
}

fn push_if(
    violations: &mut Vec<SinkWriteReceiptViolation>,
    condition: bool,
    kind: SinkWriteReceiptViolationKind,
    message: &str,
) {
    if condition {
        violations.push(SinkWriteReceiptViolation {
            kind,
            message: message.to_string(),
        });
    }
}

fn mode_requires_idempotency_key(mode: PluginSinkWriteMode) -> bool {
    matches!(
        mode,
        PluginSinkWriteMode::IdempotentUpsert
            | PluginSinkWriteMode::AppendWithIdempotencyKey
            | PluginSinkWriteMode::CompensatingRollback
    )
}

fn sink_diagnostic(code: &str, message: &str, next_step: &str) -> PluginSinkDiagnostic {
    PluginSinkDiagnostic {
        code: code.to_string(),
        message: message.to_string(),
        next_step: next_step.to_string(),
    }
}

#[cfg(test)]
mod sink_semantics_tests {
    use super::*;

    const TEST_PROVIDER: &str = "test-provider";
    const TEST_VERSION: &str = "0.1.0";
    const TEST_ABI: &str = "2026-01-01";
    const TEST_OPERATION: &str = "write_fixture";
    const TEST_HASH: &str = "hash";
    const TEST_ENDPOINT: &str = "redacted:Endpoint:endpoint-ref-hash";
    const TEST_AUTHORITY: &str = "redacted:Credential:authority-ref-hash";
    const TEST_IDEMPOTENCY: &str = "idempotency_ref_hash";
    const TEST_TRANSACTION: &str = "transaction_ref_hash";
    const TEST_SCHEMA_COLUMN: &str = "customer_id";
    const TEST_TIMEOUT_MILLIS: u64 = 30_000;
    const TEST_MAX_ROWS: u64 = 1_000;
    const TEST_MAX_BYTES: u64 = 1_048_576;

    fn policy(
        kind: SharedSinkTargetKind,
        format: SharedSinkFormat,
        write_mode: SharedSinkWriteMode,
    ) -> SharedSinkPolicyFacts {
        SharedSinkPolicyFacts {
            target: SharedSinkTargetFacts {
                kind,
                identity: TEST_ENDPOINT.to_string(),
                authority_ref: Some(TEST_AUTHORITY.to_string()),
            },
            format,
            write_mode,
            allow_overwrite: true,
            require_idempotency: false,
            idempotency_key: Some(TEST_IDEMPOTENCY.to_string()),
            supports_retry: false,
            timeout_millis: Some(TEST_TIMEOUT_MILLIS),
            transaction_ref: Some(TEST_TRANSACTION.to_string()),
            bounds: SharedSinkBoundsFacts {
                max_rows: Some(TEST_MAX_ROWS),
                max_bytes: Some(TEST_MAX_BYTES),
            },
            accepted_schema_columns: vec![TEST_SCHEMA_COLUMN.to_string()],
            redaction_fields: vec![
                "endpoint_ref".to_string(),
                "credential_ref_hash".to_string(),
            ],
        }
    }

    fn receipt(status: ExecutionReceiptStatus) -> ExecutionReceipt {
        ExecutionReceipt {
            provider: TEST_PROVIDER.to_string(),
            provider_version: TEST_VERSION.to_string(),
            abi_version: TEST_ABI.to_string(),
            operation: TEST_OPERATION.to_string(),
            mode: ExecutionMode::SinkWrite,
            product_kind: None,
            artifact_fingerprint: Some(TEST_HASH.to_string()),
            manifest_fingerprint: Some(TEST_HASH.to_string()),
            policy_fingerprint: Some(TEST_HASH.to_string()),
            runtime_budget_identity: Some(TEST_HASH.to_string()),
            adapter_fingerprint: Some(TEST_HASH.to_string()),
            params_hash: TEST_HASH.to_string(),
            input_schema_hash: Some(TEST_HASH.to_string()),
            input_data_hash: Some(TEST_HASH.to_string()),
            plan_hash: Some(TEST_HASH.to_string()),
            runner_hash: Some(TEST_HASH.to_string()),
            output_schema_hash: Some(TEST_HASH.to_string()),
            output_data_hash: Some(TEST_HASH.to_string()),
            capabilities_used: vec![ProviderCapability::SinkWrite],
            cache_decision: CacheDecision::Bypassed,
            cache_denial_reason: None,
            endpoint_ref: Some(TEST_ENDPOINT.to_string()),
            credential_ref_hash: Some(TEST_AUTHORITY.to_string()),
            idempotency_key: Some(TEST_IDEMPOTENCY.to_string()),
            transaction_ref: Some(TEST_TRANSACTION.to_string()),
            status,
            diagnostics: Vec::new(),
            provenance_edges: Vec::new(),
        }
    }

    #[test]
    fn shared_policy_accepts_supported_connector_sink_facts() {
        let cases = [
            policy(
                SharedSinkTargetKind::Memory,
                SharedSinkFormat::Json,
                SharedSinkWriteMode::DryRun,
            ),
            policy(
                SharedSinkTargetKind::NativeFile,
                SharedSinkFormat::Xlsx,
                SharedSinkWriteMode::Create,
            ),
            policy(
                SharedSinkTargetKind::NativeFile,
                SharedSinkFormat::Xls,
                SharedSinkWriteMode::Create,
            ),
            policy(
                SharedSinkTargetKind::StreamingFile,
                SharedSinkFormat::Xlsx,
                SharedSinkWriteMode::Create,
            ),
            policy(
                SharedSinkTargetKind::StreamingFile,
                SharedSinkFormat::GeneratedXml,
                SharedSinkWriteMode::Create,
            ),
            policy(
                SharedSinkTargetKind::LocalFile,
                SharedSinkFormat::ArrowIpc,
                SharedSinkWriteMode::Create,
            ),
            policy(
                SharedSinkTargetKind::S3ObjectStore,
                SharedSinkFormat::Parquet,
                SharedSinkWriteMode::Overwrite,
            ),
            policy(
                SharedSinkTargetKind::HttpWebhook,
                SharedSinkFormat::Json,
                SharedSinkWriteMode::Append,
            ),
            policy(
                SharedSinkTargetKind::Postgres,
                SharedSinkFormat::TableRows,
                SharedSinkWriteMode::TransactionalCommit,
            ),
            policy(
                SharedSinkTargetKind::LocalDuckDb,
                SharedSinkFormat::TableRows,
                SharedSinkWriteMode::Append,
            ),
            policy(
                SharedSinkTargetKind::LocalDuckDb,
                SharedSinkFormat::Parquet,
                SharedSinkWriteMode::Overwrite,
            ),
            policy(
                SharedSinkTargetKind::LocalSqlite,
                SharedSinkFormat::Parquet,
                SharedSinkWriteMode::Create,
            ),
            policy(
                SharedSinkTargetKind::LocalSqlite,
                SharedSinkFormat::Parquet,
                SharedSinkWriteMode::Append,
            ),
            policy(
                SharedSinkTargetKind::MySql,
                SharedSinkFormat::Parquet,
                SharedSinkWriteMode::Overwrite,
            ),
            policy(
                SharedSinkTargetKind::MySql,
                SharedSinkFormat::Parquet,
                SharedSinkWriteMode::Append,
            ),
        ];

        for facts in cases {
            assert_eq!(evaluate_shared_sink_policy(&facts).admitted, true);
        }
    }

    #[test]
    fn shared_policy_rejects_invalid_combinations_with_denial_classes() {
        let mut missing_identity = policy(
            SharedSinkTargetKind::LocalFile,
            SharedSinkFormat::ArrowIpc,
            SharedSinkWriteMode::Create,
        );
        missing_identity.target.identity = String::new();
        let mut missing_idempotency = policy(
            SharedSinkTargetKind::S3ObjectStore,
            SharedSinkFormat::Parquet,
            SharedSinkWriteMode::Create,
        );
        missing_idempotency.require_idempotency = true;
        missing_idempotency.idempotency_key = None;
        let unsupported_format = policy(
            SharedSinkTargetKind::HttpWebhook,
            SharedSinkFormat::Parquet,
            SharedSinkWriteMode::Append,
        );
        let unsupported_streaming_xls = policy(
            SharedSinkTargetKind::StreamingFile,
            SharedSinkFormat::Xls,
            SharedSinkWriteMode::Create,
        );
        let unsupported_sqlite_format = policy(
            SharedSinkTargetKind::LocalSqlite,
            SharedSinkFormat::ArrowIpc,
            SharedSinkWriteMode::Create,
        );
        let unsupported_sqlite_mode = policy(
            SharedSinkTargetKind::LocalSqlite,
            SharedSinkFormat::Parquet,
            SharedSinkWriteMode::Upsert,
        );
        let unsupported_mysql_mode = policy(
            SharedSinkTargetKind::MySql,
            SharedSinkFormat::Parquet,
            SharedSinkWriteMode::Upsert,
        );
        let mut mysql_without_timeout = policy(
            SharedSinkTargetKind::MySql,
            SharedSinkFormat::Parquet,
            SharedSinkWriteMode::Create,
        );
        mysql_without_timeout.timeout_millis = None;
        let mut raw_authority = policy(
            SharedSinkTargetKind::Postgres,
            SharedSinkFormat::TableRows,
            SharedSinkWriteMode::TransactionalCommit,
        );
        raw_authority.target.authority_ref =
            Some("postgres://user:password@example/db".to_string());

        assert_eq!(
            evaluate_shared_sink_policy(&missing_identity).denial_class,
            Some(SharedSinkDenialClass::MissingTargetIdentity)
        );
        assert_eq!(
            evaluate_shared_sink_policy(&missing_idempotency).denial_class,
            Some(SharedSinkDenialClass::IdempotencyRequired)
        );
        assert_eq!(
            evaluate_shared_sink_policy(&unsupported_format).denial_class,
            Some(SharedSinkDenialClass::UnsupportedFormat)
        );
        assert_eq!(
            evaluate_shared_sink_policy(&unsupported_streaming_xls).denial_class,
            Some(SharedSinkDenialClass::UnsupportedFormat)
        );
        assert_eq!(
            evaluate_shared_sink_policy(&unsupported_sqlite_format).denial_class,
            Some(SharedSinkDenialClass::UnsupportedFormat)
        );
        assert_eq!(
            evaluate_shared_sink_policy(&unsupported_sqlite_mode).denial_class,
            Some(SharedSinkDenialClass::UnsupportedWriteMode)
        );
        assert_eq!(
            evaluate_shared_sink_policy(&unsupported_mysql_mode).denial_class,
            Some(SharedSinkDenialClass::UnsupportedWriteMode)
        );
        assert!(!evaluate_shared_sink_policy(&mysql_without_timeout).admitted);
        assert_eq!(
            evaluate_shared_sink_policy(&raw_authority).denial_class,
            Some(SharedSinkDenialClass::RawAuthorityMaterial)
        );
    }

    #[test]
    fn receipt_validator_accepts_complete_redacted_sink_receipt() {
        let declaration = append_idempotent_plugin_sink_declaration("fixture-scope");
        let facts = policy(
            SharedSinkTargetKind::S3ObjectStore,
            SharedSinkFormat::Parquet,
            SharedSinkWriteMode::Create,
        );
        let validation = validate_sink_write_receipt(SinkWriteReceiptValidationInput {
            receipt: &receipt(ExecutionReceiptStatus::Succeeded),
            declaration: &declaration,
            policy: &facts,
            status_was_explicit: true,
        });

        assert!(validation.accepted);
        assert_eq!(validation.violations, Vec::new());
    }

    #[test]
    fn receipt_validator_rejects_missing_status_idempotency_and_raw_authority() {
        let declaration = append_idempotent_plugin_sink_declaration("fixture-scope");
        let facts = policy(
            SharedSinkTargetKind::S3ObjectStore,
            SharedSinkFormat::Parquet,
            SharedSinkWriteMode::Create,
        );
        let mut bad_receipt = receipt(ExecutionReceiptStatus::Denied);
        bad_receipt.idempotency_key = None;
        bad_receipt.endpoint_ref = Some("https://example.test/raw-token".to_string());

        let validation = validate_sink_write_receipt(SinkWriteReceiptValidationInput {
            receipt: &bad_receipt,
            declaration: &declaration,
            policy: &facts,
            status_was_explicit: false,
        });
        let kinds: Vec<SinkWriteReceiptViolationKind> = validation
            .violations
            .iter()
            .map(|violation| violation.kind)
            .collect();

        assert!(!validation.accepted);
        assert!(kinds.contains(&SinkWriteReceiptViolationKind::MissingExplicitStatus));
        assert!(kinds.contains(&SinkWriteReceiptViolationKind::MissingFailureDiagnostics));
        assert!(kinds.contains(&SinkWriteReceiptViolationKind::MissingRequiredIdempotency));
        assert!(kinds.contains(&SinkWriteReceiptViolationKind::RawAuthorityMaterial));
    }

    #[test]
    fn sink_declaration_helpers_validate_positive_and_negative_modes() {
        assert!(validate_plugin_sink_declaration(&dry_run_plugin_sink_declaration()).admitted);
        assert!(
            validate_plugin_sink_declaration(&create_overwrite_plugin_sink_declaration()).admitted
        );
        assert!(
            validate_plugin_sink_declaration(&transactional_plugin_sink_declaration("tx")).admitted
        );
        let invalid = PluginSinkDeclaration {
            mode: PluginSinkWriteMode::IdempotentUpsert,
            supports_dry_run: false,
            requires_idempotency_key: false,
            supports_retry: true,
            supports_transactional_commit: false,
            supports_rollback: false,
            idempotency_key_scope: None,
        };

        let validation = validate_plugin_sink_declaration(&invalid);

        assert!(!validation.admitted);
        assert!(validation
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "plugin_sink_idempotency_missing"));
    }
}
