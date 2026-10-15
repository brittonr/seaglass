#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Test data generation utility for stress and benchmark tests.
//!
//! Provides deterministic DataFrame generation with mixed column types,
//! controlled by a seed for reproducibility.

use polars::prelude::*;

const RANDOM_SEED_FALLBACK: u64 = 1;
const STRING_LENGTH_BASE: u64 = 4;
const STRING_LENGTH_SPAN: u64 = 17;
const LOWERCASE_ALPHABET_LEN: u64 = 26;
const ASCII_LOWERCASE_A: u8 = b'a';
const COLUMN_CAPACITY_CONTEXT: &str = "generated column count should fit usize";
const DATAFRAME_HEIGHT_CONTEXT: &str = "generated row count should fit usize";
const STRING_LENGTH_CONTEXT: &str = "generated string length should fit usize";
const ASCII_LOWERCASE_CONTEXT: &str = "generated lowercase byte should fit u8";
const DATAFRAME_BUILD_CONTEXT: &str = "failed to create DataFrame from generated columns";
const TEST_ROW_COUNT_CONTEXT: &str = "test row count should fit usize";
const TEST_COLUMN_COUNT_CONTEXT: &str = "test column count should fit usize";
const STRING_COLUMN_PREFIX: &str = "str_";
const INTEGER_COLUMN_PREFIX: &str = "int_";
const FLOAT_COLUMN_PREFIX: &str = "float_";
const BOOL_COLUMN_PREFIX: &str = "bool_";
const INTEGER_SEED_OFFSET: u64 = 100;
const FLOAT_SEED_OFFSET: u64 = 200;
const BOOL_SEED_OFFSET: u64 = 300;
const DEFAULT_TEST_ROWS: u32 = 100;
const MIXED_TYPE_ROW_DIVISOR: u32 = 10;
const DEFAULT_TEST_COLS: u32 = 10;
const DEFAULT_SEED: u64 = 42;
const SMALL_TEST_ROWS: u32 = 50;
const SMALL_TEST_COLS: u32 = 8;
const SINGLE_COLUMN_ROWS: u32 = 5;
const SINGLE_COLUMN_COUNT: u32 = 1;
const STRING_SINGLE_SEED: u64 = 99;
const ALTERNATE_SEED: u64 = 123;
const DIFFERENT_SEED: u64 = 2;
const INITIAL_SEED: u64 = 1;

fn u64_to_usize(value: u64, context: &str) -> usize {
    match usize::try_from(value) {
        Ok(converted) => converted,
        Err(error) => {
            assert!(false, "{context}: {error}");
            0
        }
    }
}

fn u64_to_u8(value: u64, context: &str) -> u8 {
    match u8::try_from(value) {
        Ok(converted) => converted,
        Err(error) => {
            assert!(false, "{context}: {error}");
            0
        }
    }
}

fn dataframe_or_empty(result: PolarsResult<DataFrame>, context: &str) -> DataFrame {
    match result {
        Ok(data_frame) => data_frame,
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            DataFrame::empty()
        }
    }
}

#[derive(Clone, Copy)]
struct DataFrameSpec {
    rows: u32,
    cols: u32,
    seed: u64,
}

/// Generate a DataFrame with mixed column types.
///
/// Column naming: `str_0`, `str_1`, ..., `int_0`, ..., `float_0`, ..., `bool_0`, ...
/// Type distribution: ~25% each of string, i64, f64, bool (remainder goes to string).
fn generate_dataframe(spec: DataFrameSpec) -> DataFrame {
    let rows = spec.rows;
    let cols = spec.cols;
    let seed = spec.seed;
    debug_assert!(rows > 0, "rows must be positive");
    debug_assert!(cols > 0, "cols must be positive");

    let bool_cols = cols / 4;
    let float_cols = cols / 4;
    let int_cols = cols / 4;
    let str_cols = cols
        .saturating_sub(bool_cols)
        .saturating_sub(float_cols)
        .saturating_sub(int_cols);

    let cap = u64_to_usize(u64::from(cols), COLUMN_CAPACITY_CONTEXT);
    let mut columns: Vec<Column> = Vec::with_capacity(cap);

    for column_index in 0..str_cols {
        columns.push(generate_string_column(
            &format!("{STRING_COLUMN_PREFIX}{column_index}"),
            rows,
            seed.wrapping_add(u64::from(column_index)),
        ));
    }
    for column_index in 0..int_cols {
        columns.push(generate_int_column(
            &format!("{INTEGER_COLUMN_PREFIX}{column_index}"),
            rows,
            seed.wrapping_add(INTEGER_SEED_OFFSET.saturating_add(u64::from(column_index))),
        ));
    }
    for column_index in 0..float_cols {
        columns.push(generate_float_column(
            &format!("{FLOAT_COLUMN_PREFIX}{column_index}"),
            rows,
            seed.wrapping_add(FLOAT_SEED_OFFSET.saturating_add(u64::from(column_index))),
        ));
    }
    for column_index in 0..bool_cols {
        columns.push(generate_bool_column(
            &format!("{BOOL_COLUMN_PREFIX}{column_index}"),
            rows,
            seed.wrapping_add(BOOL_SEED_OFFSET.saturating_add(u64::from(column_index))),
        ));
    }

    let height = u64_to_usize(u64::from(rows), DATAFRAME_HEIGHT_CONTEXT);
    dataframe_or_empty(DataFrame::new(height, columns), DATAFRAME_BUILD_CONTEXT)
}

/// Simple deterministic pseudo-random number generator (xorshift64).
/// Not cryptographic — just needs to produce varied, reproducible data.
fn xorshift64(state: &mut u64) -> u64 {
    let mut next_state = *state;
    next_state ^= next_state << 13;
    next_state ^= next_state >> 7;
    next_state ^= next_state << 17;
    *state = next_state;
    next_state
}

fn generate_string_column(name: &str, rows: u32, seed: u64) -> Column {
    let mut state = seed.max(RANDOM_SEED_FALLBACK);
    let values: Vec<String> = (0..rows)
        .map(|_| {
            let next_value = xorshift64(&mut state);
            let n = STRING_LENGTH_BASE.saturating_add(next_value % STRING_LENGTH_SPAN);
            let cap = u64_to_usize(n, STRING_LENGTH_CONTEXT);
            (0..cap)
                .map(|_| {
                    let next_character = xorshift64(&mut state);
                    let n = next_character % LOWERCASE_ALPHABET_LEN;
                    let lowercase_letter = u64_to_u8(n, ASCII_LOWERCASE_CONTEXT);
                    char::from(ASCII_LOWERCASE_A.saturating_add(lowercase_letter))
                })
                .collect::<String>()
        })
        .collect();
    Column::new(name.into(), &values)
}

fn generate_int_column(name: &str, rows: u32, seed: u64) -> Column {
    let mut state = seed.max(RANDOM_SEED_FALLBACK);
    let values: Vec<i64> = (0..rows)
        .map(|_| {
            let next_value = xorshift64(&mut state);
            (next_value % 1_000_000) as i64 - 500_000
        })
        .collect();
    Column::new(name.into(), &values)
}

fn generate_float_column(name: &str, rows: u32, seed: u64) -> Column {
    let mut state = seed.max(RANDOM_SEED_FALLBACK);
    let values: Vec<f64> = (0..rows)
        .map(|_| {
            let next_value = xorshift64(&mut state);
            (next_value % 1_000_000) as f64 / 100.0 - 5_000.0
        })
        .collect();
    Column::new(name.into(), &values)
}

fn generate_bool_column(name: &str, rows: u32, seed: u64) -> Column {
    let mut state = seed.max(RANDOM_SEED_FALLBACK);
    let values: Vec<bool> = (0..rows)
        .map(|_| {
            let next_value = xorshift64(&mut state);
            next_value % 2 == 0
        })
        .collect();
    Column::new(name.into(), &values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_correct_dimensions() {
        let data_frame = generate_dataframe(DataFrameSpec {
            rows: DEFAULT_TEST_ROWS,
            cols: DEFAULT_TEST_COLS,
            seed: DEFAULT_SEED,
        });
        let expected_rows = u64_to_usize(u64::from(DEFAULT_TEST_ROWS), TEST_ROW_COUNT_CONTEXT);
        let expected_columns =
            u64_to_usize(u64::from(DEFAULT_TEST_COLS), TEST_COLUMN_COUNT_CONTEXT);
        assert_eq!(data_frame.height(), expected_rows);
        assert_eq!(data_frame.width(), expected_columns);
    }

    #[test]
    fn deterministic_with_same_seed() {
        let first_data_frame = generate_dataframe(DataFrameSpec {
            rows: SMALL_TEST_ROWS,
            cols: SMALL_TEST_COLS,
            seed: ALTERNATE_SEED,
        });
        let second_data_frame = generate_dataframe(DataFrameSpec {
            rows: SMALL_TEST_ROWS,
            cols: SMALL_TEST_COLS,
            seed: ALTERNATE_SEED,
        });
        assert_eq!(
            first_data_frame, second_data_frame,
            "same seed must produce identical DataFrames"
        );
    }

    #[test]
    fn different_seeds_produce_different_data() {
        let first_data_frame = generate_dataframe(DataFrameSpec {
            rows: SMALL_TEST_ROWS,
            cols: SMALL_TEST_COLS,
            seed: INITIAL_SEED,
        });
        let second_data_frame = generate_dataframe(DataFrameSpec {
            rows: SMALL_TEST_ROWS,
            cols: SMALL_TEST_COLS,
            seed: DIFFERENT_SEED,
        });
        assert_ne!(
            first_data_frame, second_data_frame,
            "different seeds should produce different DataFrames"
        );
    }

    #[test]
    fn has_mixed_column_types() {
        let data_frame = generate_dataframe(DataFrameSpec {
            rows: DEFAULT_TEST_ROWS / MIXED_TYPE_ROW_DIVISOR,
            cols: SMALL_TEST_COLS,
            seed: DEFAULT_SEED,
        });
        let dtypes: Vec<DataType> = data_frame.dtypes().into_iter().collect();

        let has_string = dtypes.iter().any(|dtype| matches!(dtype, DataType::String));
        let has_int = dtypes.iter().any(|dtype| matches!(dtype, DataType::Int64));
        let has_float = dtypes
            .iter()
            .any(|dtype| matches!(dtype, DataType::Float64));
        let has_bool = dtypes
            .iter()
            .any(|dtype| matches!(dtype, DataType::Boolean));

        assert!(has_string, "should have string columns");
        assert!(has_int, "should have i64 columns");
        assert!(has_float, "should have f64 columns");
        assert!(has_bool, "should have bool columns");
    }

    #[test]
    fn single_column() {
        let data_frame = generate_dataframe(DataFrameSpec {
            rows: SINGLE_COLUMN_ROWS,
            cols: SINGLE_COLUMN_COUNT,
            seed: STRING_SINGLE_SEED,
        });
        let expected_columns =
            u64_to_usize(u64::from(SINGLE_COLUMN_COUNT), TEST_COLUMN_COUNT_CONTEXT);
        assert_eq!(data_frame.width(), expected_columns);
        assert!(matches!(data_frame.dtypes()[0], DataType::String));
    }
}
