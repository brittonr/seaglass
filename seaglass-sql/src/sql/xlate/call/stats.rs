// Pure statistical moment, compensated sum, MAD, and regression aggregate helpers.

/// Sample skewness (`G1`) or sample excess kurtosis (`G2`) of non-NULL values.
fn sample_moment_statistic(values: Expr, is_kurtosis: bool) -> Expr {
    let count_f64 = values.clone().count().cast(DataType::Float64);
    let deviation = values.clone() - values.mean();
    let moment = |power: i32| deviation.clone().pow(power).sum() / count_f64.clone();
    let second_moment = moment(2);
    let (statistic, min_samples) = if is_kurtosis {
        let g2 = moment(4) / (second_moment.clone() * second_moment.clone()) - lit(3.0);
        let corrected = ((count_f64.clone() + lit(1.0)) * g2 + lit(6.0))
            * (count_f64.clone() - lit(1.0))
            / ((count_f64.clone() - lit(2.0)) * (count_f64.clone() - lit(3.0)));
        (corrected, 4.0)
    } else {
        let g1 = moment(3) / second_moment.clone().pow(1.5);
        let corrected = g1 * (count_f64.clone() * (count_f64.clone() - lit(1.0))).sqrt()
            / (count_f64.clone() - lit(2.0));
        (corrected, 3.0)
    };
    debug_assert!(min_samples >= 3.0);
    debug_assert!(!is_kurtosis || min_samples >= 4.0);
    when(
        count_f64
            .lt(lit(min_samples))
            .or(second_moment.eq(lit(0.0))),
    )
    .then(lit(NULL).cast(DataType::Float64))
    .otherwise(statistic)
}

fn compensated_total(values: impl Iterator<Item = f64>) -> f64 {
    let mut sum = 0.0;
    let mut correction = 0.0;
    for value in values {
        let adjusted = value - correction;
        let next = sum + adjusted;
        correction = (next - sum) - adjusted;
        sum = next;
    }
    sum
}

fn compensated_column(column: Column, is_mean: bool) -> PolarsResult<Column> {
    let list = column.as_materialized_series().list()?;
    let mut output = Vec::with_capacity(list.len());
    for idx in 0..list.len() {
        let Some(values) = list.get_as_series(idx) else {
            output.push(None);
            continue;
        };
        let numbers: Vec<f64> = values
            .cast(&DataType::Float64)?
            .f64()?
            .iter()
            .flatten()
            .collect();
        if numbers.is_empty() {
            output.push(None);
            continue;
        }
        let total = compensated_total(numbers.iter().copied());
        output.push(Some(if is_mean {
            total / numbers.len() as f64
        } else {
            total
        }));
    }
    debug_assert_eq!(output.len(), list.len());
    debug_assert_eq!(column.len(), list.len());
    Ok(Series::new(column.name().clone(), output).into_column())
}

fn median_value(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let mid_idx = values.len() / 2;
    Some(if values.len() % 2 == 0 {
        values[mid_idx.saturating_sub(1)].midpoint(values[mid_idx])
    } else {
        values[mid_idx]
    })
}

fn mad_column(column: Column) -> PolarsResult<Column> {
    let list = column.as_materialized_series().list()?;
    let mut output = Vec::with_capacity(list.len());
    for idx in 0..list.len() {
        let Some(values) = list.get_as_series(idx) else {
            output.push(None);
            continue;
        };
        let mut numbers: Vec<f64> = values
            .cast(&DataType::Float64)?
            .f64()?
            .iter()
            .flatten()
            .collect();
        let Some(median) = median_value(&mut numbers) else {
            output.push(None);
            continue;
        };
        let mut deviations: Vec<f64> = numbers.into_iter().map(|v| (v - median).abs()).collect();
        output.push(median_value(&mut deviations));
    }
    debug_assert_eq!(output.len(), list.len());
    debug_assert_eq!(column.len(), list.len());
    Ok(Series::new(column.name().clone(), output).into_column())
}

fn population_kurtosis(values: Expr) -> Expr {
    let count_f64 = values.clone().count().cast(DataType::Float64);
    let deviation = values.clone() - values.mean();
    let moment = |power: i32| deviation.clone().pow(power).sum() / count_f64.clone();
    let second_moment = moment(2);
    let g2 = moment(4) / (second_moment.clone() * second_moment.clone()) - lit(3.0);
    when(count_f64.eq(lit(0.0)).or(second_moment.eq(lit(0.0))))
        .then(lit(NULL).cast(DataType::Float64))
        .otherwise(g2)
}

/// SQL-standard `REGR_*(y, x)` aggregates over non-NULL pairs.
fn regression_aggregate(name: &str, y_expr: Expr, x_expr: Expr) -> Expr {
    debug_assert_ne!(name.len(), 0);
    debug_assert!(name.starts_with("REGR_"));
    let paired = y_expr
        .clone()
        .is_not_null()
        .and(x_expr.clone().is_not_null());
    let mask = |val: Expr| {
        when(paired.clone())
            .then(val.cast(DataType::Float64))
            .otherwise(lit(NULL).cast(DataType::Float64))
    };
    let (masked_y, masked_x) = (mask(y_expr), mask(x_expr));
    let count_i64 = paired.cast(DataType::Int64).sum();
    let (avg_x, avg_y) = (masked_x.clone().mean(), masked_y.clone().mean());
    let (dx, dy) = (masked_x - avg_x.clone(), masked_y - avg_y.clone());
    let sxx = (dx.clone() * dx.clone()).sum();
    let syy = (dy.clone() * dy.clone()).sum();
    let sxy = (dx * dy).sum();
    let null_f64 = || lit(NULL).cast(DataType::Float64);
    let is_empty = count_i64.clone().eq(lit(0_i64));
    let is_flat_x = sxx.clone().eq(lit(0.0));
    let slope = sxy.clone() / sxx.clone();
    match name {
        "REGR_COUNT" => count_i64,
        "REGR_AVGX" => avg_x,
        "REGR_AVGY" => avg_y,
        "REGR_SXX" => when(is_empty).then(null_f64()).otherwise(sxx),
        "REGR_SYY" => when(is_empty).then(null_f64()).otherwise(syy),
        "REGR_SXY" => when(is_empty).then(null_f64()).otherwise(sxy),
        "REGR_SLOPE" => when(is_empty.or(is_flat_x))
            .then(null_f64())
            .otherwise(slope),
        "REGR_INTERCEPT" => when(is_empty.or(is_flat_x))
            .then(null_f64())
            .otherwise(avg_y - slope * avg_x),
        _ => when(is_empty.or(is_flat_x))
            .then(null_f64())
            .when(syy.clone().eq(lit(0.0)))
            .then(lit(1.0))
            .otherwise(sxy.clone() * sxy / (sxx * syy)),
    }
}
