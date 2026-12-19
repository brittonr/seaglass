//! Polars backend adapter for mapping execution plans.
//!
//! Imperative shell: owns DataFrame/LazyFrame/Expr access and translates backend
//! failures into mapping runtime errors.

use crate::execution_plan::MappingExecutionPlan;
use crate::executor::MappingExecutorError;
use crate::transform_generator::TransformGenerator;
use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_types::mapping_schema::{
    ErrorHandling, MappingCheckType, ValidationConfig, ValidationRule,
};

pub struct PolarsMappingBackend;

impl PolarsMappingBackend {
    pub fn execute(
        dataframe: DataFrame,
        plan: &MappingExecutionPlan,
    ) -> Result<DataFrame, MappingExecutorError> {
        let lazy = Self::execute_lazy(dataframe.lazy(), plan)?;
        Ok(lazy.collect_in_memory()?)
    }

    pub fn execute_lazy(
        dataframe: LazyFrame,
        plan: &MappingExecutionPlan,
    ) -> Result<LazyFrame, MappingExecutorError> {
        let mut result = dataframe;
        let mut select_exprs = Vec::with_capacity(plan.transform_intents().len());

        for intent in plan.transform_intents() {
            let expr = TransformGenerator::generate_polars_expr_from_intent(intent)?;
            select_exprs.push(expr);
        }

        if !select_exprs.is_empty() {
            result = result.with_columns(&select_exprs);
        }

        if let Some(validation) = plan.validation() {
            result = apply_validation(result, validation)?;
        }

        if !plan.target_fields().is_empty() {
            let exprs = plan
                .target_fields()
                .iter()
                .map(|field| col(field.as_str()))
                .collect::<Vec<_>>();
            result = result.select(&exprs);
        }

        Ok(result)
    }
}

fn apply_validation(
    mut dataframe: LazyFrame,
    validation: &ValidationConfig,
) -> Result<LazyFrame, MappingExecutorError> {

    let mut existing_columns = if matches!(validation.on_error, ErrorHandling::Fail)
        && validation.validation_rules.as_ref().is_some_and(|rules| !rules.is_empty())
    {
        dataframe
            .collect_schema()?
            .iter()
            .map(|(name, _)| name.to_string())
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let mut result = dataframe;
    let mut fail_flags = Vec::new();

    if let Some(rules) = &validation.validation_rules {
        for (index, rule) in rules.iter().enumerate() {
            let validation_expr = create_validation_expr(rule)?;

            match validation.on_error {
                ErrorHandling::Skip => {
                    result = result.filter(validation_expr);
                }
                ErrorHandling::Fail => {
                    let mut flag = format!("_seaglass_valid_{index}");
                    while existing_columns.contains(&flag) {
                        flag.push('_');
                    }
                    existing_columns.push(flag.clone());
                    result = result.with_column(validation_expr.alias(&flag));
                    fail_flags.push((flag, rule.field.clone()));
                }
                ErrorHandling::Default => {
                    let default_lit = default_value_lit(rule)?;
                    let replacement = when(validation_expr)
                        .then(col(&rule.field))
                        .otherwise(default_lit)
                        .alias(&rule.field);
                    result = result.with_column(replacement);
                }
            }
        }
    }

    if fail_flags.is_empty() {
        return Ok(result);
    }

    // Keep checks before target projection and block pushdowns across this
    // materialization boundary so even lazy consumers cannot skip invalid rows.
    let optimizations = OptFlags::default()
        & !OptFlags::PROJECTION_PUSHDOWN
        & !OptFlags::PREDICATE_PUSHDOWN
        & !OptFlags::SLICE_PUSHDOWN;
    Ok(result.map(
        move |dataframe| {
            for (flag, field) in &fail_flags {
                let values = dataframe.column(flag)?.bool()?;
                if values.null_count() > 0 || !values.all() {
                    return Err(PolarsError::ComputeError(
                        format!("mapping validation failed for field `{field}`").into(),
                    ));
                }
            }
            Ok(dataframe)
        },
        optimizations,
        None,
        Some("seaglass mapping validation"),
    ))
}

fn create_validation_expr(rule: &ValidationRule) -> Result<Expr, MappingExecutorError> {
    let column_expr = col(&rule.field);

    let expr = match &rule.rule {
        MappingCheckType::NotNull => column_expr.is_not_null(),
        MappingCheckType::Regex => regex_validation_expr(&column_expr, rule)?,
        MappingCheckType::Range => range_validation_expr(&column_expr, rule)?,
        MappingCheckType::Length => length_validation_expr(&column_expr, rule)?,
    };

    Ok(expr)
}

fn regex_validation_expr(
    column_expr: &Expr,
    rule: &ValidationRule,
) -> Result<Expr, MappingExecutorError> {
    let Some(pattern) = &rule.pattern else {
        return Err(MappingExecutorError::ValidationError(
            "Regex rule requires pattern".to_string(),
        ));
    };

    Ok(column_expr
        .clone()
        .str()
        .contains(lit(pattern.as_str()), false))
}

fn range_validation_expr(
    column_expr: &Expr,
    rule: &ValidationRule,
) -> Result<Expr, MappingExecutorError> {
    match (rule.min, rule.max) {
        (Some(min), Some(max)) => Ok(column_expr
            .clone()
            .gt_eq(lit(min))
            .and(column_expr.clone().lt_eq(lit(max)))),
        (Some(min), None) => Ok(column_expr.clone().gt_eq(lit(min))),
        (None, Some(max)) => Ok(column_expr.clone().lt_eq(lit(max))),
        (None, None) => Err(MappingExecutorError::ValidationError(
            "Range rule requires at least one of min or max".to_string(),
        )),
    }
}

fn length_validation_expr(
    column_expr: &Expr,
    rule: &ValidationRule,
) -> Result<Expr, MappingExecutorError> {
    let len_expr = column_expr.clone().str().len_chars();
    match (rule.min_length, rule.max_length) {
        (Some(min), Some(max)) => Ok(len_expr
            .clone()
            .gt_eq(lit(min))
            .and(len_expr.lt_eq(lit(max)))),
        (Some(min), None) => Ok(len_expr.gt_eq(lit(min))),
        (None, Some(max)) => Ok(len_expr.lt_eq(lit(max))),
        (None, None) => Err(MappingExecutorError::ValidationError(
            "Length rule requires at least one of min_length or max_length".to_string(),
        )),
    }
}

fn default_value_lit(rule: &ValidationRule) -> Result<Expr, MappingExecutorError> {
    let value = rule.default_value.as_ref().ok_or_else(|| {
        MappingExecutorError::ValidationError(
            "ErrorHandling::Default requires a default_value on the rule".to_string(),
        )
    })?;

    match value {
        serde_json::Value::String(s) => Ok(lit(s.clone())),
        serde_json::Value::Number(n) => default_number_lit(n),
        serde_json::Value::Bool(b) => Ok(lit(*b)),
        serde_json::Value::Null => Ok(lit(NULL)),
        other => Err(MappingExecutorError::ValidationError(format!(
            "Unsupported default_value type: {other}"
        ))),
    }
}

fn default_number_lit(number: &serde_json::Number) -> Result<Expr, MappingExecutorError> {
    if let Some(integer) = number.as_i64() {
        return Ok(lit(integer));
    }

    if let Some(float) = number.as_f64() {
        return Ok(lit(float));
    }

    Err(MappingExecutorError::ValidationError(format!(
        "Unsupported numeric default_value: {number}"
    )))
}
