pub fn default_sdk_limits() -> AbiLimits {
    AbiLimits {
        max_name_bytes: DEFAULT_MAX_NAME_BYTES,
        max_parameters: DEFAULT_MAX_PARAMETERS,
        max_plan_depth: DEFAULT_MAX_PLAN_DEPTH,
        max_plan_steps: DEFAULT_MAX_PLAN_STEPS,
        max_payload_bytes: DEFAULT_MAX_PAYLOAD_BYTES,
        max_rows: DEFAULT_MAX_ROWS,
        max_endpoint_bytes: DEFAULT_MAX_ENDPOINT_BYTES,
    }
}

pub fn default_declarative_conformance_policy() -> PluginConformancePolicy {
    PluginConformancePolicy {
        limits: default_sdk_limits(),
        allowed_capabilities: vec![ProviderCapability::PureTransformPlan],
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambiguous_params,
        reason = "published step helper preserves id/from/to ordering"
    )
)]
pub fn rename_column_step(
    id: &str,
    from: &str,
    to: &str,
) -> Result<TransformPlanStep, SdkBuildError> {
    require_non_empty(RequiredText {
        field: "step_id",
        value: id,
    })?;
    require_non_empty(RequiredText {
        field: "from_column",
        value: from,
    })?;
    require_non_empty(RequiredText {
        field: "to_column",
        value: to,
    })?;
    debug_assert!(!from.trim().is_empty());
    debug_assert!(!to.trim().is_empty());
    Ok(TransformPlanStep {
        id: id.to_string(),
        op: TransformPlanOp::RenameColumn {
            from: from.to_string(),
            to: to.to_string(),
        },
    })
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambiguous_params,
        reason = "published step helper preserves id/column ordering"
    )
)]
pub fn remove_column_step(id: &str, name: &str) -> Result<TransformPlanStep, SdkBuildError> {
    require_non_empty(RequiredText {
        field: "step_id",
        value: id,
    })?;
    require_non_empty(RequiredText {
        field: "column_name",
        value: name,
    })?;
    Ok(TransformPlanStep {
        id: id.to_string(),
        op: TransformPlanOp::RemoveColumn {
            name: name.to_string(),
        },
    })
}

pub fn reorder_columns_step(
    id: &str,
    names: Vec<FieldName>,
) -> Result<TransformPlanStep, SdkBuildError> {
    require_non_empty(RequiredText {
        field: "step_id",
        value: id,
    })?;
    if names.is_empty() {
        return Err(SdkBuildError {
            field: "column_order",
            message: "must not be empty",
        });
    }
    Ok(TransformPlanStep {
        id: id.to_string(),
        op: TransformPlanOp::ReorderColumns { names },
    })
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambiguous_params,
        reason = "published step helper preserves id/column ordering"
    )
)]
pub fn add_literal_column_step(
    id: &str,
    name: &str,
    value: AbiValue,
) -> Result<TransformPlanStep, SdkBuildError> {
    require_non_empty(RequiredText {
        field: "step_id",
        value: id,
    })?;
    require_non_empty(RequiredText {
        field: "column_name",
        value: name,
    })?;
    Ok(TransformPlanStep {
        id: id.to_string(),
        op: TransformPlanOp::AddLiteralColumn {
            name: name.to_string(),
            value,
        },
    })
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambiguous_params,
        reason = "published step helper preserves id/expression ordering"
    )
)]
pub fn filter_expr_step(id: &str, expression: &str) -> Result<TransformPlanStep, SdkBuildError> {
    require_non_empty(RequiredText {
        field: "step_id",
        value: id,
    })?;
    require_non_empty(RequiredText {
        field: "expression",
        value: expression,
    })?;
    Ok(TransformPlanStep {
        id: id.to_string(),
        op: TransformPlanOp::FilterExpr {
            expression: expression.to_string(),
        },
    })
}

pub fn project_step(
    id: &str,
    expressions: Vec<PlanExpression>,
) -> Result<TransformPlanStep, SdkBuildError> {
    require_non_empty(RequiredText {
        field: "step_id",
        value: id,
    })?;
    if expressions.is_empty() {
        return Err(SdkBuildError {
            field: "project_expressions",
            message: "must not be empty",
        });
    }
    Ok(TransformPlanStep {
        id: id.to_string(),
        op: TransformPlanOp::Project { expressions },
    })
}

pub fn declarative_plan(steps: Vec<TransformPlanStep>) -> TransformPlan {
    TransformPlan {
        steps,
        output_schema: TableSchemaRef::SameAsInput,
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    }
}
