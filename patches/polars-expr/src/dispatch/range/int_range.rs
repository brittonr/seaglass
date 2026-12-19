use polars_core::prelude::*;
use polars_core::with_match_physical_integer_polars_type;
use polars_ops::series::new_int_range;

use super::utils::{ensure_items_contain_exactly_one_value, numeric_ranges_impl_broadcast};

const CAPACITY_FACTOR: usize = 5;

pub(super) fn int_range(s: &[Column], step: i64, dtype: DataType) -> PolarsResult<Column> {
    let start = &s[0];
    let end = &s[1];
    let name = start.name();

    ensure_items_contain_exactly_one_value(&[start, end], &["start", "end"])?;

    // Done by type coercion
    assert!(dtype.is_integer());
    assert_eq!(start.dtype(), &dtype);
    assert_eq!(end.dtype(), &dtype);

    with_match_physical_integer_polars_type!(dtype, |$T| {
        let start_v = get_first_series_value::<$T>(start)?;
        let end_v = get_first_series_value::<$T>(end)?;
        new_int_range::<$T>(start_v, end_v, step, name.clone()).map(Column::from)
    })
}

fn get_first_series_value<T>(s: &Column) -> PolarsResult<T::Native>
where
    T: PolarsIntegerType,
{
    let ca: &ChunkedArray<T> = s.as_materialized_series().as_any().downcast_ref().unwrap();
    let value_opt = ca.get(0);
    let value =
        value_opt.ok_or_else(|| polars_err!(ComputeError: "invalid null input for `int_range`"))?;
    Ok(value)
}

pub(super) fn int_ranges(s: &[Column], dtype: DataType) -> PolarsResult<Column> {
    let start = &s[0];
    let end = &s[1];
    let step = &s[2];

    let start = start.i64()?;
    let end = end.i64()?;
    let step = step.i64()?;

    let len = std::cmp::max(start.len(), end.len());
    let mut builder = ListPrimitiveChunkedBuilder::<Int64Type>::new(
        // The name should follow our left hand rule.
        start.name().clone(),
        len,
        len * CAPACITY_FACTOR,
        DataType::Int64,
    );

    let range_impl =
        |start: i64, end: i64, step: i64, builder: &mut ListPrimitiveChunkedBuilder<Int64Type>| {
            match step {
                0 => polars_bail!(ComputeError: "step must not be zero"),
                1 => builder.append_values_iter_trusted_len(start..end),
                _ => {
                    let count = if (step > 0 && start < end) || (step < 0 && start > end) {
                        (start.abs_diff(end) - 1) / step.unsigned_abs() + 1
                    } else {
                        0
                    };
                    let count = usize::try_from(count).map_err(|_| {
                        polars_err!(ComputeError: "integer range length exceeds platform capacity")
                    })?;
                    let mut value = start;
                    builder.append_values_iter_trusted_len((0..count).map(|_| {
                        let current = value;
                        // Emitted values stay in range; only the unused final update may wrap.
                        value = value.wrapping_add(step);
                        current
                    }));
                },
            };
            Ok(())
        };

    let column = numeric_ranges_impl_broadcast(start, end, step, range_impl, &mut builder)?;

    if dtype != DataType::Int64 {
        column.cast(&DataType::List(Box::new(dtype)))
    } else {
        Ok(column)
    }
}
