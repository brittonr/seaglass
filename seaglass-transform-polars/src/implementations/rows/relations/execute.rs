pub fn execute_join(
    request: JoinExecution<'_>,
) -> Result<DataFrame, seaglass_types::errors::SchemaError> {
    assert!(MAX_JOIN_KEYS > 0);
    assert!(CROSS_JOIN_WARNING_THRESHOLD > 0);

    validate_join_key_limits(request.left_on, request.right_on)?;

    if request.join_kind == JoinKind::Cross {
        return execute_cross_join(request.left, request.right, request.suffix);
    }

    validate_join_key_pair(request.left_on, request.right_on)?;
    validate_columns_exist(request.left, request.left_on, "left")?;
    validate_columns_exist(request.right, request.right_on, "right")?;

    let left_exprs: Vec<Expr> = request
        .left_on
        .iter()
        .map(|column_name| col(column_name.as_str()))
        .collect();
    let right_exprs: Vec<Expr> = request
        .right_on
        .iter()
        .map(|column_name| col(column_name.as_str()))
        .collect();

    if request.join_kind == JoinKind::Right {
        return execute_right_join(
            request.left,
            request.right,
            left_exprs,
            right_exprs,
            request.suffix,
        );
    }

    execute_standard_join(StandardJoinExecution {
        left: request.left,
        right: request.right,
        join_kind: request.join_kind,
        left_exprs,
        right_exprs,
        suffix: request.suffix,
    })
}

fn validate_join_key_limits(
    left_on: &[String],
    right_on: &[String],
) -> Result<(), seaglass_types::errors::SchemaError> {
    if left_on.len() > MAX_JOIN_KEYS {
        return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
            parameter: "left_on".to_string(),
            value: format!("{left_on:?}"),
            reason: format!("Too many join keys (max {MAX_JOIN_KEYS})"),
        });
    }
    if right_on.len() > MAX_JOIN_KEYS {
        return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
            parameter: "right_on".to_string(),
            value: format!("{right_on:?}"),
            reason: format!("Too many join keys (max {MAX_JOIN_KEYS})"),
        });
    }
    Ok(())
}

fn validate_join_key_pair(
    left_on: &[String],
    right_on: &[String],
) -> Result<(), seaglass_types::errors::SchemaError> {
    debug_assert!(left_on.iter().all(|key| !key.trim().is_empty()));
    debug_assert!(right_on.iter().all(|key| !key.trim().is_empty()));
    if left_on.len() != right_on.len() {
        return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
            parameter: "right_on".to_string(),
            value: format!("{right_on:?}"),
            reason: format!(
                "left_on has {} keys but right_on has {} keys — they must match",
                left_on.len(),
                right_on.len()
            ),
        });
    }

    if left_on.is_empty() {
        return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
            parameter: "left_on".to_string(),
            value: "[]".to_string(),
            reason:
                "At least one join key column is required (use cross join for cartesian product)"
                    .to_string(),
        });
    }

    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "backend execution reports provider failures as structured errors instead of panicking on input data"
    )
)]
fn execute_cross_join(
    left: &DataFrame,
    right: &DataFrame,
    suffix: &str,
) -> Result<DataFrame, seaglass_types::errors::SchemaError> {
    let projected_rows = (left.height() as u64).saturating_mul(right.height() as u64);
    let warning_threshold_rows =
        CROSS_JOIN_WARNING_THRESHOLD.saturating_mul(CROSS_JOIN_WARNING_THRESHOLD);
    if projected_rows > warning_threshold_rows {
        tracing::warn!(
            "Cross join will produce {} rows ({} × {})",
            projected_rows,
            left.height(),
            right.height()
        );
    }

    left.clone()
        .lazy()
        .cross_join(right.clone().lazy(), Some(suffix.into()))
        .collect_in_memory()
        .map_err(|e| {
            seaglass_types::errors::SchemaError::ConfigurationError(format!(
                "Cross join failed: {e}"
            ))
        })
}

fn execute_right_join(
    left: &DataFrame,
    right: &DataFrame,
    left_exprs: Vec<Expr>,
    right_exprs: Vec<Expr>,
    suffix: &str,
) -> Result<DataFrame, seaglass_types::errors::SchemaError> {
    let mut join_args = JoinArgs::new(JoinType::Left).with_suffix(Some(suffix.into()));
    join_args.maintain_order = MaintainOrderJoin::Left;

    right
        .clone()
        .lazy()
        .join(left.clone().lazy(), right_exprs, left_exprs, join_args)
        .collect_in_memory()
        .map_err(|e| {
            seaglass_types::errors::SchemaError::ConfigurationError(format!(
                "Right join failed: {e}"
            ))
        })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "backend execution reports provider failures as structured errors instead of panicking on input data"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "join kinds are a closed execution domain validated before backend dispatch"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn execute_standard_join(
    request: StandardJoinExecution<'_>,
) -> Result<DataFrame, seaglass_types::errors::SchemaError> {
    let join_type = match request.join_kind {
        JoinKind::Inner => JoinType::Inner,
        JoinKind::Left => JoinType::Left,
        JoinKind::Full => JoinType::Full,
        JoinKind::Right | JoinKind::Cross => JoinType::Inner,
    };

    let mut join_args = JoinArgs::new(join_type).with_suffix(Some(request.suffix.into()));
    join_args.maintain_order = MaintainOrderJoin::Left;

    request
        .left
        .clone()
        .lazy()
        .join(
            request.right.clone().lazy(),
            request.left_exprs,
            request.right_exprs,
            join_args,
        )
        .collect_in_memory()
        .map_err(|e| {
            seaglass_types::errors::SchemaError::ConfigurationError(format!("Join failed: {e}"))
        })
}

// Validate that all named columns exist in the DataFrame.
