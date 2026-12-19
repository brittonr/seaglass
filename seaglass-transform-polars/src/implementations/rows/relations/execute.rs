pub fn execute_join(
    request: JoinExecution<'_>,
) -> Result<LazyFrame, seaglass_types::errors::SchemaError> {
    assert!(MAX_JOIN_KEYS > 0);
    assert!(CROSS_JOIN_WARNING_THRESHOLD > 0);

    validate_join_key_limits(request.left_on, request.right_on)?;
    // An empty suffix would append nothing and leave two columns with one name; the name
    // check below assumes a non-empty suffix.
    if request.suffix.is_empty() {
        return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
            parameter: "suffix".to_string(),
            value: String::new(),
            reason: "must not be empty; it is appended to a join-source column whose name the \
                     node input already has"
                .to_string(),
        });
    }

    let JoinExecution {
        mut left,
        mut right,
        join_kind,
        left_on,
        right_on,
        suffix,
    } = request;
    if join_kind == JoinKind::Cross {
        let left_schema = join_input_schema(&mut left)?;
        let right_schema = join_input_schema(&mut right)?;
        validate_join_output_names(left_schema.as_ref(), right_schema.as_ref(), right_on, suffix)?;
        let joined = left.cross_join(right, Some(suffix.into()));
        return checked_join_plan(joined, "Cross join failed");
    }

    validate_join_key_pair(left_on, right_on)?;
    let left_schema = join_input_schema(&mut left)?;
    let right_schema = join_input_schema(&mut right)?;
    validate_columns_exist(left_schema.as_ref(), left_on, "left")?;
    validate_columns_exist(right_schema.as_ref(), right_on, "right")?;
    validate_join_key_dtypes(left_schema.as_ref(), right_schema.as_ref(), left_on, right_on)?;
    validate_join_output_names(left_schema.as_ref(), right_schema.as_ref(), right_on, suffix)?;

    let left_exprs: Vec<Expr> = left_on
        .iter()
        .map(|column_name| col(column_name.as_str()))
        .collect();
    let right_exprs: Vec<Expr> = right_on
        .iter()
        .map(|column_name| col(column_name.as_str()))
        .collect();

    if join_kind == JoinKind::Right {
        let layout = RightJoinLayout {
            left_names: left_schema.iter_names().map(ToString::to_string).collect(),
            right_names: right_schema.iter_names().map(ToString::to_string).collect(),
            left_on,
            right_on,
            suffix,
        };
        return plan_right_join(
            StandardJoinExecution {
                left,
                right,
                join_kind,
                left_exprs,
                right_exprs,
                suffix,
            },
            &layout,
        );
    }

    plan_standard_join(StandardJoinExecution {
        left,
        right,
        join_kind,
        left_exprs,
        right_exprs,
        suffix,
    })
}

/// Log when a cross join's projected row count exceeds the warning threshold.
pub fn warn_if_large_cross_join(left_rows: usize, right_rows: usize) {
    let projected_rows = (left_rows as u64).saturating_mul(right_rows as u64);
    let warning_threshold_rows =
        CROSS_JOIN_WARNING_THRESHOLD.saturating_mul(CROSS_JOIN_WARNING_THRESHOLD);
    if projected_rows > warning_threshold_rows {
        tracing::warn!(
            "Cross join will produce {} rows ({} × {})",
            projected_rows,
            left_rows,
            right_rows
        );
    }
}

fn join_input_schema(
    input: &mut LazyFrame,
) -> Result<SchemaRef, seaglass_types::errors::SchemaError> {
    input.collect_schema().map_err(|e| {
        seaglass_types::errors::SchemaError::ConfigurationError(format!("Join failed: {e}"))
    })
}

/// Resolve the joined plan's schema so key dtype and naming conflicts fail
/// here, with the same message an eager join would report.
fn checked_join_plan(
    mut joined: LazyFrame,
    failure: &str,
) -> Result<LazyFrame, seaglass_types::errors::SchemaError> {
    debug_assert!(!failure.is_empty(), "join failure label must not be empty");
    joined.collect_schema().map_err(|e| {
        seaglass_types::errors::SchemaError::ConfigurationError(format!("{failure}: {e}"))
    })?;
    Ok(joined)
}

/// Resolve a standard join's schema, leaving the cause unlabelled.
///
/// The executor's join node already reports `Join failed: <cause>`; a label here made the
/// CLI print `Join failed: Join failed: datatypes of join keys don't match ...`.
fn checked_join_plan_unlabelled(
    mut joined: LazyFrame,
) -> Result<LazyFrame, seaglass_types::errors::SchemaError> {
    joined
        .collect_schema()
        .map_err(|e| seaglass_types::errors::SchemaError::ConfigurationError(e.to_string()))?;
    Ok(joined)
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

/// Refuse join keys whose types cannot meet, in the caller's own terms.
///
/// Polars upcasts two numeric keys losslessly and otherwise requires equal dtypes; its
/// refusal names the plan's expressions, and a right join plans as a swapped left join, so
/// the sides read backwards and the node input's key appears as `__sg_left_0`.
fn validate_join_key_dtypes(
    left_schema: &polars::prelude::Schema,
    right_schema: &polars::prelude::Schema,
    left_on: &[String],
    right_on: &[String],
) -> Result<(), seaglass_types::errors::SchemaError> {
    for (left_key, right_key) in left_on.iter().zip(right_on) {
        let (Some(left_dtype), Some(right_dtype)) =
            (left_schema.get(left_key.as_str()), right_schema.get(right_key.as_str()))
        else {
            // Existence is validated separately; a missing key reports its own error.
            continue;
        };
        if left_dtype == right_dtype || numeric_join_dtypes_meet(left_dtype, right_dtype) {
            continue;
        }
        return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
            parameter: "right_on".to_string(),
            value: right_key.clone(),
            reason: format!(
                "join key '{left_key}' holds {left_dtype} in the node input but '{right_key}' \
                 holds {right_dtype} in the join source; both keys need the same type, so \
                 convert one of them first with ToString, ToInt, or ToFloat"
            ),
        });
    }
    Ok(())
}

/// Whether Polars upcasts two numeric join keys losslessly.
///
/// Polars upcasts within a family (wider integer, `Float32` to `Float64`) and refuses an
/// integer beside a float with "no other type was available to cast to". Treating every
/// numeric pair as compatible let that message escape instead of the parameter error below.
fn numeric_join_dtypes_meet(left: &polars::prelude::DataType, right: &polars::prelude::DataType) -> bool {
    use polars::prelude::DataType;
    match (left, right) {
        (DataType::Float32, DataType::Float64) | (DataType::Float64, DataType::Float32) => true,
        _ => {
            left.is_integer() && right.is_integer()
                || matches!(
                    (left, right),
                    (DataType::Float32 | DataType::Float64, DataType::Float32 | DataType::Float64)
                )
        }
    }
}

/// Refuse a join whose right-hand columns would repeat an output name.
///
/// A join-source column keeps its name unless the node input already has it, in which case
/// `suffix` is appended; that suffixed name can itself already exist, in either input. Polars
/// then reports `duplicate: column 'name_right' is duplicate`, which names neither the suffix
/// parameter nor the two columns that met, so the check happens here.
fn validate_join_output_names(
    left_schema: &polars::prelude::Schema,
    right_schema: &polars::prelude::Schema,
    right_on: &[String],
    suffix: &str,
) -> Result<(), seaglass_types::errors::SchemaError> {
    debug_assert!(!suffix.is_empty());
    let left_names: std::collections::HashSet<&str> =
        left_schema.iter_names().map(|name| name.as_str()).collect();
    let mut taken: std::collections::HashSet<String> =
        left_names.iter().map(|name| (*name).to_string()).collect();
    for name in right_schema.iter_names() {
        // A key column is coalesced into the node input's key, so it is not an output column.
        if right_on.iter().any(|key| key == name.as_str()) {
            continue;
        }
        let output = if left_names.contains(name.as_str()) {
            format!("{name}{suffix}")
        } else {
            name.to_string()
        };
        if taken.insert(output.clone()) {
            continue;
        }
        let reason = if left_names.contains(output.as_str()) {
            format!(
                "the join source's column '{name}' becomes '{output}', which the node input \
                 already has; choose a different suffix"
            )
        } else {
            format!(
                "the join source's column '{name}' becomes '{output}', which another \
                 join-source column already produces; choose a different suffix"
            )
        };
        return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
            parameter: "suffix".to_string(),
            value: suffix.to_string(),
            reason,
        });
    }
    Ok(())
}

/// Column names that fix a right join's output layout.
struct RightJoinLayout<'a> {
    left_names: Vec<String>,
    right_names: Vec<String>,
    left_on: &'a [String],
    right_on: &'a [String],
    suffix: &'a str,
}

/// Prefix for the temporary names the left columns carry through a right join. It is
/// extended until no right column starts with it, so a temporary name cannot collide
/// with a right column; each right column blocks at most one candidate prefix.
fn right_join_temp_prefix(right_names: &[String]) -> String {
    let mut prefix = String::from("__sg_left_");
    for _ in 0..=right_names.len() {
        if !right_names.iter().any(|name| name.starts_with(&prefix)) {
            break;
        }
        prefix.insert(0, '_');
    }
    prefix
}

/// The temporary name of the left column at `index`.
fn right_join_temp_name(prefix: &str, index: usize) -> String {
    format!("{prefix}{index}")
}

/// The output columns of a right join: a left join's layout, so changing `join_type`
/// never renames or reorders columns. Left columns come first and a left key column is
/// filled from its right key, which keeps the key of a row that has no left match.
/// Right non-key columns follow, with `suffix` added where a left column has the name.
fn right_join_projection(layout: &RightJoinLayout<'_>, prefix: &str) -> Vec<Expr> {
    let mut projection = Vec::with_capacity(layout.left_names.len() + layout.right_names.len());
    for (index, name) in layout.left_names.iter().enumerate() {
        let right_key = layout
            .left_on
            .iter()
            .zip(layout.right_on)
            .find(|(left_key, _)| *left_key == name)
            .map(|(_, right_key)| right_key);
        let source = match right_key {
            Some(right_key) => col(right_key.as_str()),
            None => col(right_join_temp_name(prefix, index)),
        };
        projection.push(source.alias(name.as_str()));
    }
    for name in &layout.right_names {
        if layout.right_on.contains(name) {
            continue;
        }
        let output = if layout.left_names.contains(name) {
            format!("{name}{}", layout.suffix)
        } else {
            name.clone()
        };
        projection.push(col(name.as_str()).alias(output));
    }
    projection
}

// SQL RIGHT JOIN keeps every right row in right-input order, so the plan is a left join
// with swapped inputs. The left columns carry temporary names through it, and a final
// projection restores the left join's column layout.
fn plan_right_join(
    request: StandardJoinExecution<'_>,
    layout: &RightJoinLayout<'_>,
) -> Result<LazyFrame, seaglass_types::errors::SchemaError> {
    debug_assert_eq!(request.join_kind, JoinKind::Right);
    let prefix = right_join_temp_prefix(&layout.right_names);
    let renamed_left = request.left.select(
        layout
            .left_names
            .iter()
            .enumerate()
            .map(|(index, name)| col(name.as_str()).alias(right_join_temp_name(&prefix, index)))
            .collect::<Vec<_>>(),
    );
    let left_key_exprs: Vec<Expr> = layout
        .left_on
        .iter()
        .filter_map(|key| layout.left_names.iter().position(|name| name == key))
        .map(|index| col(right_join_temp_name(&prefix, index)))
        .collect();
    debug_assert_eq!(left_key_exprs.len(), request.right_exprs.len());

    let mut join_args = JoinArgs::new(JoinType::Left).with_suffix(Some(request.suffix.into()));
    join_args.maintain_order = MaintainOrderJoin::Left;

    let joined = request
        .right
        .join(renamed_left, request.right_exprs, left_key_exprs, join_args)
        .select(right_join_projection(layout, &prefix));
    checked_join_plan(
        joined,
        "Right join failed (planned as a swapped left join, so 'left' is the join source)",
    )
    .map_err(|error| restore_right_join_message(error, layout, &prefix))
}

/// Put the node input's column names back into a failed right-join plan's message.
///
/// The plan renames left columns to `__sg_left_<index>` so they survive the swapped join;
/// Polars then reports a dtype mismatch against `__sg_left_0`, which names nothing the
/// operator wrote. The plan's "left" side is the join source, which the failure label says.
fn restore_right_join_message(
    error: seaglass_types::errors::SchemaError,
    layout: &RightJoinLayout<'_>,
    prefix: &str,
) -> seaglass_types::errors::SchemaError {
    let seaglass_types::errors::SchemaError::ConfigurationError(message) = error else {
        return error;
    };
    let mut restored = message;
    for (index, name) in layout.left_names.iter().enumerate() {
        restored = restored.replace(&right_join_temp_name(prefix, index), name);
    }
    seaglass_types::errors::SchemaError::ConfigurationError(restored)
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
fn plan_standard_join(
    request: StandardJoinExecution<'_>,
) -> Result<LazyFrame, seaglass_types::errors::SchemaError> {
    let join_type = match request.join_kind {
        JoinKind::Inner => JoinType::Inner,
        JoinKind::Left => JoinType::Left,
        JoinKind::Full => JoinType::Full,
        JoinKind::Right | JoinKind::Cross => JoinType::Inner,
    };

    // Coalescing keeps one key column under the `left_on` name, filled from either side. A
    // full join otherwise kept the right key as `<key>_right`, so a row with no left match
    // had a null key, unlike every other join type.
    let mut join_args = JoinArgs::new(join_type)
        .with_suffix(Some(request.suffix.into()))
        .with_coalesce(JoinCoalesce::CoalesceColumns);
    join_args.maintain_order = MaintainOrderJoin::Left;

    let joined = request.left.join(
        request.right,
        request.left_exprs,
        request.right_exprs,
        join_args,
    );
    checked_join_plan_unlabelled(joined)
}

// Validate that all named columns exist in the DataFrame.
