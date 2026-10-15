/// Overall schema compatibility state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginSchemaCompatibilityState {
    Compatible,
    Warning,
    Breaking,
}

/// Explicit schema evolution change classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginSchemaChangeClass {
    AddedNullableColumn,
    AddedRequiredColumn,
    RemovedColumn,
    RenamedColumn,
    TypeWidening,
    TypeNarrowing,
    TypeChanged,
    NullabilityRelaxed,
    NullabilityRestricted,
    OrderingChanged,
    EndpointSchemaChanged,
    SemanticVersionMismatch,
}

/// One schema evolution diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSchemaEvolutionDiagnostic {
    pub path: String,
    pub change_class: PluginSchemaChangeClass,
    pub state: PluginSchemaCompatibilityState,
    pub message: String,
    pub next_step: String,
}

/// Schema diff result for one declared table or endpoint contract.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSchemaEvolutionDiff {
    pub state: PluginSchemaCompatibilityState,
    pub review_required: bool,
    pub diagnostics: Vec<PluginSchemaEvolutionDiagnostic>,
}

/// Approval facts for schema upgrade gates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSchemaUpgradeApproval {
    pub warning_reviewed: bool,
    pub breaking_reviewed: bool,
    pub migration_evidence_provided: bool,
}

/// Schema upgrade gate result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSchemaUpgradeDecision {
    pub admitted: bool,
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Classify a table schema change without shell state.
pub fn classify_plugin_schema_evolution(
    old_schema: &TableSchema,
    new_schema: &TableSchema,
) -> PluginSchemaEvolutionDiff {
    let mut diagnostics = Vec::new();
    classify_field_presence(old_schema, new_schema, &mut diagnostics);
    classify_common_fields(old_schema, new_schema, &mut diagnostics);
    classify_ordering(old_schema, new_schema, &mut diagnostics);
    schema_diff_from_diagnostics(diagnostics)
}

/// Classify a named endpoint schema change.
pub fn classify_plugin_endpoint_schema_evolution(
    endpoint_name: &str,
    old_schema: &TableSchema,
    new_schema: &TableSchema,
) -> PluginSchemaEvolutionDiff {
    let mut diff = classify_plugin_schema_evolution(old_schema, new_schema);
    if !diff.diagnostics.is_empty() {
        diff.diagnostics.push(schema_diagnostic(
            &format!("endpoint.{endpoint_name}"),
            PluginSchemaChangeClass::EndpointSchemaChanged,
            PluginSchemaCompatibilityState::Warning,
        ));
        diff = schema_diff_from_diagnostics(diff.diagnostics);
    }
    diff
}

/// Gate plugin upgrade/admission on schema compatibility review evidence.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new schema compatibility states must fail compilation until upgrade admission semantics are defined"
    )
)]
pub fn evaluate_plugin_schema_upgrade(
    diff: &PluginSchemaEvolutionDiff,
    approval: PluginSchemaUpgradeApproval,
) -> PluginSchemaUpgradeDecision {
    match diff.state {
        PluginSchemaCompatibilityState::Compatible => schema_upgrade_accepted(),
        PluginSchemaCompatibilityState::Warning if approval.warning_reviewed => {
            schema_upgrade_accepted()
        }
        PluginSchemaCompatibilityState::Warning => PluginSchemaUpgradeDecision {
            admitted: false,
            code: "plugin_schema_warning_review_required".to_string(),
            message: "plugin schema changes require warning review".to_string(),
            next_step: "review schema diagnostics before admission".to_string(),
        },
        PluginSchemaCompatibilityState::Breaking
            if approval.breaking_reviewed && approval.migration_evidence_provided =>
        {
            schema_upgrade_accepted()
        }
        PluginSchemaCompatibilityState::Breaking => PluginSchemaUpgradeDecision {
            admitted: false,
            code: "plugin_schema_breaking_review_required".to_string(),
            message: "plugin schema changes are breaking without migration evidence".to_string(),
            next_step: "provide migration evidence and explicit breaking-change review".to_string(),
        },
    }
}

fn classify_field_presence(
    old_schema: &TableSchema,
    new_schema: &TableSchema,
    diagnostics: &mut Vec<PluginSchemaEvolutionDiagnostic>,
) {
    for new_field in &new_schema.fields {
        if old_schema
            .fields
            .iter()
            .any(|old_field| old_field.name == new_field.name)
        {
            continue;
        }
        if old_schema
            .fields
            .iter()
            .any(|old_field| field_shape_matches(old_field, new_field))
        {
            continue;
        }
        let change_class = if new_field.nullable {
            PluginSchemaChangeClass::AddedNullableColumn
        } else {
            PluginSchemaChangeClass::AddedRequiredColumn
        };
        diagnostics.push(schema_diagnostic(
            &format!("field.{}", new_field.name),
            change_class,
            schema_state_for_change(change_class),
        ));
    }
    for old_field in &old_schema.fields {
        if new_schema
            .fields
            .iter()
            .any(|new_field| new_field.name == old_field.name)
        {
            continue;
        }
        if let Some(new_field) = new_schema.fields.iter().find(|new_field| {
            new_field.name != old_field.name && field_shape_matches(old_field, new_field)
        }) {
            diagnostics.push(schema_diagnostic(
                &format!("field.{}->{}", old_field.name, new_field.name),
                PluginSchemaChangeClass::RenamedColumn,
                PluginSchemaCompatibilityState::Warning,
            ));
        } else {
            diagnostics.push(schema_diagnostic(
                &format!("field.{}", old_field.name),
                PluginSchemaChangeClass::RemovedColumn,
                PluginSchemaCompatibilityState::Breaking,
            ));
        }
    }
}

fn classify_common_fields(
    old_schema: &TableSchema,
    new_schema: &TableSchema,
    diagnostics: &mut Vec<PluginSchemaEvolutionDiagnostic>,
) {
    for old_field in &old_schema.fields {
        let Some(new_field) = new_schema
            .fields
            .iter()
            .find(|new_field| new_field.name == old_field.name)
        else {
            continue;
        };
        if old_field.data_type != new_field.data_type {
            let change_class = classify_type_change(&old_field.data_type, &new_field.data_type);
            diagnostics.push(schema_diagnostic(
                &format!("field.{}.type", old_field.name),
                change_class,
                schema_state_for_change(change_class),
            ));
        }
        if old_field.nullable != new_field.nullable {
            let change_class = if new_field.nullable {
                PluginSchemaChangeClass::NullabilityRelaxed
            } else {
                PluginSchemaChangeClass::NullabilityRestricted
            };
            diagnostics.push(schema_diagnostic(
                &format!("field.{}.nullable", old_field.name),
                change_class,
                schema_state_for_change(change_class),
            ));
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "schema ordering comparison allocates and sorts temporary field-name collections"
    )
)]
fn classify_ordering(
    old_schema: &TableSchema,
    new_schema: &TableSchema,
    diagnostics: &mut Vec<PluginSchemaEvolutionDiagnostic>,
) {
    let old_names = old_schema
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .collect::<Vec<_>>();
    let new_names = new_schema
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .collect::<Vec<_>>();
    let mut old_sorted = old_names.clone();
    let mut new_sorted = new_names.clone();
    old_sorted.sort_unstable();
    new_sorted.sort_unstable();
    if old_names != new_names && old_sorted == new_sorted {
        diagnostics.push(schema_diagnostic(
            "fields.order",
            PluginSchemaChangeClass::OrderingChanged,
            PluginSchemaCompatibilityState::Warning,
        ));
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "field shape comparison uses derived equality over owned schema types"
    )
)]
fn field_shape_matches(old_field: &FieldSchema, new_field: &FieldSchema) -> bool {
    old_field.data_type == new_field.data_type && old_field.nullable == new_field.nullable
}

fn classify_type_change(old_type: &AbiDataType, new_type: &AbiDataType) -> PluginSchemaChangeClass {
    if is_type_widening(old_type, new_type) {
        return PluginSchemaChangeClass::TypeWidening;
    }
    if is_type_narrowing(old_type, new_type) {
        return PluginSchemaChangeClass::TypeNarrowing;
    }
    PluginSchemaChangeClass::TypeChanged
}

fn is_type_widening(old_type: &AbiDataType, new_type: &AbiDataType) -> bool {
    matches!(
        (old_type, new_type),
        (AbiDataType::Int64, AbiDataType::Float64) | (AbiDataType::Date, AbiDataType::DateTime)
    )
}

fn is_type_narrowing(old_type: &AbiDataType, new_type: &AbiDataType) -> bool {
    matches!(
        (old_type, new_type),
        (AbiDataType::Float64, AbiDataType::Int64) | (AbiDataType::DateTime, AbiDataType::Date)
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "schema diff reduction uses iterator folding over owned diagnostic collections"
    )
)]
fn schema_diff_from_diagnostics(
    diagnostics: Vec<PluginSchemaEvolutionDiagnostic>,
) -> PluginSchemaEvolutionDiff {
    let state = diagnostics.iter().fold(
        PluginSchemaCompatibilityState::Compatible,
        |current, diagnostic| strongest_schema_state(current, diagnostic.state),
    );
    PluginSchemaEvolutionDiff {
        state,
        review_required: state != PluginSchemaCompatibilityState::Compatible,
        diagnostics,
    }
}

const fn strongest_schema_state(
    current: PluginSchemaCompatibilityState,
    candidate: PluginSchemaCompatibilityState,
) -> PluginSchemaCompatibilityState {
    match (current, candidate) {
        (PluginSchemaCompatibilityState::Breaking, _)
        | (_, PluginSchemaCompatibilityState::Breaking) => PluginSchemaCompatibilityState::Breaking,
        (PluginSchemaCompatibilityState::Warning, _)
        | (_, PluginSchemaCompatibilityState::Warning) => PluginSchemaCompatibilityState::Warning,
        _ => PluginSchemaCompatibilityState::Compatible,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new schema change classes must fail compilation until compatibility severity is defined"
    )
)]
const fn schema_state_for_change(
    change_class: PluginSchemaChangeClass,
) -> PluginSchemaCompatibilityState {
    match change_class {
        PluginSchemaChangeClass::AddedNullableColumn | PluginSchemaChangeClass::TypeWidening => {
            PluginSchemaCompatibilityState::Compatible
        }
        PluginSchemaChangeClass::RenamedColumn
        | PluginSchemaChangeClass::NullabilityRelaxed
        | PluginSchemaChangeClass::OrderingChanged
        | PluginSchemaChangeClass::EndpointSchemaChanged
        | PluginSchemaChangeClass::SemanticVersionMismatch => {
            PluginSchemaCompatibilityState::Warning
        }
        PluginSchemaChangeClass::AddedRequiredColumn
        | PluginSchemaChangeClass::RemovedColumn
        | PluginSchemaChangeClass::TypeNarrowing
        | PluginSchemaChangeClass::TypeChanged
        | PluginSchemaChangeClass::NullabilityRestricted => {
            PluginSchemaCompatibilityState::Breaking
        }
    }
}

fn schema_diagnostic(
    path: &str,
    change_class: PluginSchemaChangeClass,
    state: PluginSchemaCompatibilityState,
) -> PluginSchemaEvolutionDiagnostic {
    PluginSchemaEvolutionDiagnostic {
        path: path.to_string(),
        change_class,
        state,
        message: schema_message(change_class).to_string(),
        next_step: schema_next_step(state).to_string(),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new schema change classes must fail compilation until stable diagnostic text is defined"
    )
)]
const fn schema_message(change_class: PluginSchemaChangeClass) -> &'static str {
    match change_class {
        PluginSchemaChangeClass::AddedNullableColumn => "nullable column was added",
        PluginSchemaChangeClass::AddedRequiredColumn => "required column was added",
        PluginSchemaChangeClass::RemovedColumn => "column was removed",
        PluginSchemaChangeClass::RenamedColumn => "column appears to be renamed",
        PluginSchemaChangeClass::TypeWidening => "column type was widened",
        PluginSchemaChangeClass::TypeNarrowing => "column type was narrowed",
        PluginSchemaChangeClass::TypeChanged => "column type changed incompatibly",
        PluginSchemaChangeClass::NullabilityRelaxed => "column nullability was relaxed",
        PluginSchemaChangeClass::NullabilityRestricted => "column nullability was restricted",
        PluginSchemaChangeClass::OrderingChanged => "field ordering changed",
        PluginSchemaChangeClass::EndpointSchemaChanged => "endpoint schema changed",
        PluginSchemaChangeClass::SemanticVersionMismatch => {
            "semantic version does not match schema compatibility"
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new schema compatibility states must fail compilation until stable operator guidance is defined"
    )
)]
const fn schema_next_step(state: PluginSchemaCompatibilityState) -> &'static str {
    match state {
        PluginSchemaCompatibilityState::Compatible => {
            "allow when host policy permits compatible schema changes"
        }
        PluginSchemaCompatibilityState::Warning => {
            "review warning and capture approval before admission"
        }
        PluginSchemaCompatibilityState::Breaking => {
            "provide migration evidence and explicit breaking-change approval"
        }
    }
}

fn schema_upgrade_accepted() -> PluginSchemaUpgradeDecision {
    PluginSchemaUpgradeDecision {
        admitted: true,
        code: "plugin_schema_upgrade_accepted".to_string(),
        message: "plugin schema evolution is approved for admission".to_string(),
        next_step: "continue install or admission".to_string(),
    }
}
