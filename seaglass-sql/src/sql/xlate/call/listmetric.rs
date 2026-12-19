// Pure list sum, float product, dot/cosine/distance metrics, and cross-product helpers.

#[derive(Clone, Copy)]
enum ListMetric {
    Dot,
    NegativeDot,
    Distance,
    CosineSimilarity,
    CosineDistance,
}

/// Sum signed-integer list elements in Int128 so overflow becomes an error, not a panic.
fn list_sum_expr(values: Expr, name: &'static str) -> Expr {
    values.map(
        move |column| {
            let DataType::List(inner) = column.dtype() else {
                return Ok(column);
            };
            if !matches!(
                inner.as_ref(),
                DataType::Int8 | DataType::Int16 | DataType::Int32 | DataType::Int64
            ) {
                return Ok(column.list()?.lst_sum()?.into_column());
            }
            let lists = column.list()?;
            let mut rows: Vec<Option<i64>> = Vec::with_capacity(lists.len());
            for row in lists.amortized_iter() {
                let Some(row) = row else {
                    rows.push(None);
                    continue;
                };
                let casted = row.as_ref().cast(&DataType::Int64)?;
                let mut total: i128 = 0;
                for val in casted.i64()?.iter().flatten() {
                    total = total.checked_add(i128::from(val)).ok_or_else(|| {
                        PolarsError::ComputeError(
                            format!("{name} overflowed the 64-bit integer range").into(),
                        )
                    })?;
                }
                let is_in_range = match inner.as_ref() {
                    DataType::Int8 => i8::try_from(total).is_ok(),
                    DataType::Int16 => i16::try_from(total).is_ok(),
                    DataType::Int32 => i32::try_from(total).is_ok(),
                    _ => i64::try_from(total).is_ok(),
                };
                if !is_in_range {
                    return Err(PolarsError::ComputeError(
                        format!("{name} overflowed its element integer range").into(),
                    ));
                }
                let total_i64 = i64::try_from(total).map_err(|_| {
                    PolarsError::ComputeError(
                        format!("{name} overflowed its element integer range").into(),
                    )
                })?;
                rows.push(Some(total_i64));
            }
            let output = Series::new(column.name().clone(), rows).cast(inner.as_ref())?;
            Ok(output.into_column())
        },
        |_, field| {
            let dtype = match field.dtype() {
                DataType::List(inner) => match inner.as_ref() {
                    DataType::Boolean => DataType::UInt32,
                    DataType::Null => DataType::Null,
                    inner_dtype => inner_dtype.clone(),
                },
                dtype => dtype.clone(),
            };
            Ok(Field::new(field.name().clone(), dtype))
        },
    )
}

/// Multiply non-NULL list elements as Float64; all-NULL/empty lists give NULL.
fn list_product_float_expr(values: Expr) -> Expr {
    values.map(
        |column| {
            let lists = column.list()?;
            let mut rows: Vec<Option<f64>> = Vec::with_capacity(lists.len());
            for row in lists.amortized_iter() {
                let Some(row) = row else {
                    rows.push(None);
                    continue;
                };
                let casted = row.as_ref().cast(&DataType::Float64)?;
                let floats = casted.f64()?;
                let mut product = 1.0_f64;
                let mut has_value = false;
                for val in floats.iter().flatten() {
                    product *= val;
                    has_value = true;
                }
                rows.push(has_value.then_some(product));
            }
            Ok(Series::new(column.name().clone(), rows).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
    )
}

fn list_metric_kind(name: &str) -> Option<ListMetric> {
    match name {
        "LIST_DOT_PRODUCT" => Some(ListMetric::Dot),
        "LIST_NEGATIVE_DOT_PRODUCT" => Some(ListMetric::NegativeDot),
        "LIST_DISTANCE" => Some(ListMetric::Distance),
        "LIST_COSINE_SIMILARITY" => Some(ListMetric::CosineSimilarity),
        "LIST_COSINE_DISTANCE" => Some(ListMetric::CosineDistance),
        _ => None,
    }
}

fn list_metric_value(metric: ListMetric, left: &[f64], right: &[f64]) -> f64 {
    debug_assert_eq!(left.len(), right.len());
    let dot: f64 = left.iter().zip(right).map(|(l, r)| l * r).sum();
    let value = if matches!(metric, ListMetric::Dot) {
        dot
    } else if matches!(metric, ListMetric::NegativeDot) {
        -dot
    } else if matches!(metric, ListMetric::Distance) {
        left.iter()
            .zip(right)
            .map(|(l, r)| (l - r).powi(2))
            .sum::<f64>()
            .sqrt()
    } else {
        let left_norm = left.iter().map(|v| v * v).sum::<f64>();
        let right_norm = right.iter().map(|v| v * v).sum::<f64>();
        let similarity = if left_norm == 0.0 || right_norm == 0.0 {
            -1.0
        } else {
            dot / (left_norm * right_norm).sqrt()
        };
        if matches!(metric, ListMetric::CosineDistance) {
            1.0 - similarity
        } else {
            similarity
        }
    };
    debug_assert!(!matches!(metric, ListMetric::Distance) || value >= 0.0 || value.is_nan());
    if value == 0.0 {
        0.0
    } else {
        value
    }
}

fn list_metric_values(column: &Series, side: &str) -> PolarsResult<Vec<f64>> {
    let casted = column.cast(&DataType::Float64)?;
    let floats = casted.f64()?;
    if floats.null_count() > 0 {
        return Err(PolarsError::ComputeError(
            format!("list metric: {side} argument can not contain NULL values").into(),
        ));
    }
    Ok(floats.iter().flatten().collect())
}

fn list_metric_column(
    left: &Column,
    right: &Column,
    name: &str,
    metric: ListMetric,
) -> PolarsResult<Column> {
    let left_lists = left.as_materialized_series().list()?;
    let right_lists = right.as_materialized_series().list()?;
    if left_lists.len() != right_lists.len() {
        return Err(PolarsError::ShapeMismatch(
            format!(
                "{name}: list inputs must have the same number of rows, got '{}' and '{}'",
                left_lists.len(),
                right_lists.len()
            )
            .into(),
        ));
    }
    let mut output = Vec::with_capacity(left_lists.len());
    for idx in 0..left_lists.len() {
        let (Some(left_series), Some(right_series)) = (
            left_lists.get_as_series(idx),
            right_lists.get_as_series(idx),
        ) else {
            output.push(None);
            continue;
        };
        let (left_vals, right_vals) = (
            list_metric_values(&left_series, "left")?,
            list_metric_values(&right_series, "right")?,
        );
        if left_vals.len() != right_vals.len() {
            return Err(PolarsError::ComputeError(
                format!(
                    "{name}: list dimensions must be equal, got left length '{}' and right length '{}'",
                    left_vals.len(),
                    right_vals.len()
                )
                .into(),
            ));
        }
        output.push(Some(list_metric_value(metric, &left_vals, &right_vals)));
    }
    debug_assert_eq!(output.len(), left_lists.len());
    debug_assert_ne!(name.len(), 0);
    Ok(Series::new(left.name().clone(), output).into_column())
}

fn translate_list_metric(
    func: &sqlparser::ast::Function,
    name: &str,
    metric: ListMetric,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    if [0, 1]
        .into_iter()
        .filter_map(|idx| function_argument_expr(func, idx))
        .any(expression_is_null_literal)
    {
        return Ok(lit(NULL).cast(DataType::Float64));
    }
    let args = translate_function_extract_args(func, now_utc)?;
    require_args(name, &args, 2)?;
    let metric_name = name.to_string();
    Ok(args[0].clone().map_many(
        move |columns| list_metric_column(&columns[0], &columns[1], &metric_name, metric),
        &[args[1].clone()],
        |_, fields| Ok(Field::new(fields[0].name().clone(), DataType::Float64)),
    ))
}
