use std::collections::BTreeSet;

/// Host policy for materialized provider execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterializedRunPolicy {
    Deny,
    Allow,
}

/// Supported plan-operation family names used by host-owned lowering.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum TransformPlanOpKind {
    RenameColumn,
    RemoveColumn,
    ReorderColumns,
    AddLiteralColumn,
    FilterExpr,
    Project,
}

/// Default provider-plugin runtime policy: declarative plans only.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeclarativePluginRuntimePolicy {
    pub limits: AbiLimits,
    pub allowed_capabilities: Vec<ProviderCapability>,
    pub materialized_run: MaterializedRunPolicy,
    pub supported_plan_ops: Vec<TransformPlanOpKind>,
}

impl DeclarativePluginRuntimePolicy {
    pub fn default_declarative(limits: AbiLimits) -> Self {
        Self {
            limits,
            allowed_capabilities: vec![ProviderCapability::PureTransformPlan],
            materialized_run: MaterializedRunPolicy::Deny,
            supported_plan_ops: first_supported_declarative_plan_ops(),
        }
    }
}

/// Host-lowered plan validated by the pure admission core.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HostLoweredTransformPlan {
    pub steps: Vec<HostLoweredTransformPlanStep>,
    pub output_schema: TableSchemaRef,
}

/// One host-owned lowered operation.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HostLoweredTransformPlanStep {
    pub id: String,
    pub op: HostLoweredTransformPlanOp,
}

/// Host-lowered declarative operation vocabulary admitted by policy.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", content = "args", rename_all = "snake_case")]
pub enum HostLoweredTransformPlanOp {
    RenameColumn { from: FieldName, to: FieldName },
    RemoveColumn { name: FieldName },
    ReorderColumns { names: Vec<FieldName> },
    AddLiteralColumn { name: FieldName, value: AbiValue },
    FilterExpr { expression: String },
    Project { expressions: Vec<PlanExpression> },
}

const FILTER_EXPR_PART_COUNT: usize = 3;
const FILTER_EXPR_FIELD_INDEX: usize = 0;
const FILTER_EXPR_OPERATOR_INDEX: usize = 1;
const FILTER_EXPR_LITERAL_INDEX: usize = 2;
const ALLOWED_FILTER_OPERATORS: &[&str] = &["==", "!=", ">", ">=", "<", "<="];
const FILTER_LITERAL_ALLOWED_PUNCTUATION: &[char] = &['-', '_', '.', ':'];

pub fn first_supported_declarative_plan_ops() -> Vec<TransformPlanOpKind> {
    vec![
        TransformPlanOpKind::RenameColumn,
        TransformPlanOpKind::RemoveColumn,
        TransformPlanOpKind::ReorderColumns,
        TransformPlanOpKind::AddLiteralColumn,
        TransformPlanOpKind::FilterExpr,
        TransformPlanOpKind::Project,
    ]
}

/// Reject materialized execution before any data-plane payload is serialized.
pub fn validate_materialized_run_admission(
    policy: &DeclarativePluginRuntimePolicy,
    requested_capabilities: &[ProviderCapability],
) -> Result<(), AbiError> {
    if requested_capabilities.contains(&ProviderCapability::MaterializedRun)
        && policy.materialized_run == MaterializedRunPolicy::Deny
    {
        return Err(abi_error(
            AbiErrorCode::CapabilityDenied,
            "capability MaterializedRun is denied by default declarative plugin policy",
        ));
    }

    validate_capabilities(requested_capabilities, &policy.allowed_capabilities)
}

/// Validate and lower a provider-returned declarative plan without backend mutation.
pub fn validate_and_lower_declarative_plan(
    plan: &TransformPlan,
    policy: &DeclarativePluginRuntimePolicy,
) -> Result<HostLoweredTransformPlan, AbiError> {
    let empty_schema = TableSchema { fields: Vec::new() };
    validate_and_lower_declarative_plan_with_schema(plan, policy, &empty_schema)
}

/// Validate and lower a provider-returned declarative plan using explicit input schema facts.
pub fn validate_and_lower_declarative_plan_with_schema(
    plan: &TransformPlan,
    policy: &DeclarativePluginRuntimePolicy,
    input_schema: &TableSchema,
) -> Result<HostLoweredTransformPlan, AbiError> {
    validate_transform_plan(plan, policy.limits)?;
    validate_materialized_run_admission(policy, &plan.required_capabilities)?;
    validate_unique_plan_step_ids(plan)?;

    let mut lowered_steps = Vec::with_capacity(plan.steps.len());
    for step in &plan.steps {
        let kind = transform_plan_op_kind(&step.op);
        if !policy.supported_plan_ops.contains(&kind) {
            return Err(abi_error(
                AbiErrorCode::UnsupportedOperation,
                &format!("unsupported declarative plan operation {kind:?}"),
            ));
        }
        lowered_steps.push(lower_supported_plan_step(step, input_schema)?);
    }

    Ok(HostLoweredTransformPlan {
        steps: lowered_steps,
        output_schema: plan.output_schema.clone(),
    })
}

pub fn transform_plan_op_kind(op: &TransformPlanOp) -> TransformPlanOpKind {
    match op {
        TransformPlanOp::RenameColumn { .. } => TransformPlanOpKind::RenameColumn,
        TransformPlanOp::RemoveColumn { .. } => TransformPlanOpKind::RemoveColumn,
        TransformPlanOp::ReorderColumns { .. } => TransformPlanOpKind::ReorderColumns,
        TransformPlanOp::AddLiteralColumn { .. } => TransformPlanOpKind::AddLiteralColumn,
        TransformPlanOp::FilterExpr { .. } => TransformPlanOpKind::FilterExpr,
        TransformPlanOp::Project { .. } => TransformPlanOpKind::Project,
    }
}

fn validate_unique_plan_step_ids(plan: &TransformPlan) -> Result<(), AbiError> {
    let mut seen = BTreeSet::new();
    for step in &plan.steps {
        if !seen.insert(step.id.as_str()) {
            return Err(abi_error(
                AbiErrorCode::InvalidParameters,
                "duplicate plan step identity",
            ));
        }
    }
    Ok(())
}

fn lower_supported_plan_step(
    step: &TransformPlanStep,
    input_schema: &TableSchema,
) -> Result<HostLoweredTransformPlanStep, AbiError> {
    let op = match &step.op {
        TransformPlanOp::RenameColumn { from, to } => {
            validate_rename_columns(input_schema, from, to)?;
            HostLoweredTransformPlanOp::RenameColumn {
                from: from.clone(),
                to: to.clone(),
            }
        }
        TransformPlanOp::RemoveColumn { name } => {
            validate_field_reference_if_schema_present(input_schema, name)?;
            HostLoweredTransformPlanOp::RemoveColumn { name: name.clone() }
        }
        TransformPlanOp::ReorderColumns { names } => {
            validate_reorder_columns(input_schema, names)?;
            HostLoweredTransformPlanOp::ReorderColumns {
                names: names.clone(),
            }
        }
        TransformPlanOp::AddLiteralColumn { name, value } => {
            validate_add_literal_column(input_schema, name, value)?;
            HostLoweredTransformPlanOp::AddLiteralColumn {
                name: name.clone(),
                value: value.clone(),
            }
        }
        TransformPlanOp::FilterExpr { expression } => {
            validate_filter_expression(input_schema, expression)?;
            HostLoweredTransformPlanOp::FilterExpr {
                expression: expression.clone(),
            }
        }
        TransformPlanOp::Project { expressions } => {
            validate_project_expressions(input_schema, expressions)?;
            HostLoweredTransformPlanOp::Project {
                expressions: expressions.clone(),
            }
        }
    };

    Ok(HostLoweredTransformPlanStep {
        id: step.id.clone(),
        op,
    })
}

fn validate_rename_columns(
    input_schema: &TableSchema,
    from: &str,
    to: &str,
) -> Result<(), AbiError> {
    validate_field_reference_if_schema_present(input_schema, from)?;
    if schema_has_fields(input_schema) && from != to && field_exists(input_schema, to) {
        return Err(abi_error(
            AbiErrorCode::InvalidSchema,
            "rename output column already exists",
        ));
    }
    Ok(())
}

fn validate_reorder_columns(
    input_schema: &TableSchema,
    names: &[FieldName],
) -> Result<(), AbiError> {
    validate_unique_names(names, "duplicate reorder column")?;
    if !schema_has_fields(input_schema) {
        return Ok(());
    }
    for name in names {
        validate_field_reference(input_schema, name)?;
    }
    if names.len() != input_schema.fields.len() {
        return Err(abi_error(
            AbiErrorCode::InvalidSchema,
            "reorder columns must include every input column exactly once",
        ));
    }
    Ok(())
}

fn validate_add_literal_column(
    input_schema: &TableSchema,
    name: &str,
    value: &AbiValue,
) -> Result<(), AbiError> {
    validate_literal_value(value)?;
    if schema_has_fields(input_schema) && field_exists(input_schema, name) {
        return Err(abi_error(
            AbiErrorCode::InvalidSchema,
            "literal output column already exists",
        ));
    }
    Ok(())
}

fn validate_project_expressions(
    input_schema: &TableSchema,
    expressions: &[PlanExpression],
) -> Result<(), AbiError> {
    require_schema(input_schema, "project requires input schema")?;
    if expressions.is_empty() {
        return Err(abi_error(
            AbiErrorCode::InvalidParameters,
            "project expressions must not be empty",
        ));
    }
    let output_names: Vec<FieldName> = expressions
        .iter()
        .map(|expression| expression.output_name.clone())
        .collect();
    validate_unique_names(&output_names, "duplicate project output column")?;
    for expression in expressions {
        validate_field_reference(input_schema, &expression.expression)?;
    }
    Ok(())
}

fn validate_filter_expression(
    input_schema: &TableSchema,
    expression: &str,
) -> Result<(), AbiError> {
    require_schema(input_schema, "filter expression requires input schema")?;
    let parts: Vec<&str> = expression.split_whitespace().collect();
    match parts.as_slice() {
        [field] => validate_boolean_filter_field(input_schema, field),
        _ if parts.len() == FILTER_EXPR_PART_COUNT => {
            let field = parts[FILTER_EXPR_FIELD_INDEX];
            let operator = parts[FILTER_EXPR_OPERATOR_INDEX];
            let literal = parts[FILTER_EXPR_LITERAL_INDEX];
            validate_field_reference(input_schema, field)?;
            validate_filter_operator(operator)?;
            validate_filter_literal(literal)
        }
        _ => Err(abi_error(
            AbiErrorCode::UnsupportedOperation,
            "filter expression is outside the allowlisted grammar",
        )),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "schema lookup and owned ABI diagnostics use non-const APIs"
    )
)]
fn validate_boolean_filter_field(input_schema: &TableSchema, field: &str) -> Result<(), AbiError> {
    match field_type(input_schema, field) {
        Some(AbiDataType::Boolean) => Ok(()),
        Some(_) => Err(abi_error(
            AbiErrorCode::InvalidSchema,
            "single-token filter expression must reference a Boolean column",
        )),
        None => Err(missing_column_error()),
    }
}

fn validate_filter_operator(operator: &str) -> Result<(), AbiError> {
    if ALLOWED_FILTER_OPERATORS.contains(&operator) {
        Ok(())
    } else {
        Err(abi_error(
            AbiErrorCode::UnsupportedOperation,
            "filter operator is outside the allowlisted grammar",
        ))
    }
}

fn validate_filter_literal(literal: &str) -> Result<(), AbiError> {
    if literal.is_empty() {
        return Err(abi_error(
            AbiErrorCode::InvalidParameters,
            "filter literal must not be empty",
        ));
    }
    if literal
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || FILTER_LITERAL_ALLOWED_PUNCTUATION.contains(&ch))
    {
        Ok(())
    } else {
        Err(abi_error(
            AbiErrorCode::UnsupportedOperation,
            "filter literal is outside the allowlisted grammar",
        ))
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "invalid literal classification constructs owned ABI diagnostics through non-const APIs"
    )
)]
fn validate_literal_value(value: &AbiValue) -> Result<(), AbiError> {
    match value {
        AbiValue::Null
        | AbiValue::Bool(_)
        | AbiValue::I64(_)
        | AbiValue::F64(_)
        | AbiValue::String(_) => Ok(()),
        AbiValue::Array(_) | AbiValue::Object(_) => Err(abi_error(
            AbiErrorCode::InvalidParameters,
            "literal column value must be scalar",
        )),
    }
}

fn validate_field_reference_if_schema_present(
    input_schema: &TableSchema,
    field: &str,
) -> Result<(), AbiError> {
    if schema_has_fields(input_schema) {
        validate_field_reference(input_schema, field)
    } else {
        Ok(())
    }
}

fn validate_field_reference(input_schema: &TableSchema, field: &str) -> Result<(), AbiError> {
    if field_exists(input_schema, field) {
        Ok(())
    } else {
        Err(missing_column_error())
    }
}

fn validate_unique_names(names: &[FieldName], message: &str) -> Result<(), AbiError> {
    let mut seen = BTreeSet::new();
    for name in names {
        if !seen.insert(name.as_str()) {
            return Err(abi_error(AbiErrorCode::InvalidSchema, message));
        }
    }
    Ok(())
}

fn require_schema(input_schema: &TableSchema, message: &str) -> Result<(), AbiError> {
    if schema_has_fields(input_schema) {
        Ok(())
    } else {
        Err(abi_error(AbiErrorCode::InvalidSchema, message))
    }
}

fn schema_has_fields(input_schema: &TableSchema) -> bool {
    !input_schema.fields.is_empty()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "schema field lookup uses iterator and string equality APIs that are not const"
    )
)]
fn field_exists(input_schema: &TableSchema, field: &str) -> bool {
    input_schema
        .fields
        .iter()
        .any(|schema_field| schema_field.name == field)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "schema type lookup clones owned field types through non-const iterator APIs"
    )
)]
fn field_type(input_schema: &TableSchema, field: &str) -> Option<AbiDataType> {
    input_schema
        .fields
        .iter()
        .find(|schema_field| schema_field.name == field)
        .map(|schema_field| schema_field.data_type.clone())
}

fn missing_column_error() -> AbiError {
    abi_error(
        AbiErrorCode::InvalidSchema,
        "plan references a missing column",
    )
}

fn abi_error(code: AbiErrorCode, message: &str) -> AbiError {
    AbiError {
        code,
        message: message.to_string(),
        provider: None,
        operation: None,
    }
}
