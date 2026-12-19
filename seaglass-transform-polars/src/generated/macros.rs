//! Functional core: macro-based numeric transformation definitions
//!
//! Numeric transformations using the new macro-based registry system
//!
//! This demonstrates the dramatic code reduction possible with macro-based transformations.
//! Each transformation goes from ~50 lines to ~5-10 lines while maintaining full functionality.

use crate::registry::*;
type SchemaError = seaglass_types::errors::SchemaError;

use polars::prelude::*;

/// Type alias for transformation registry collection
/// Simplifies the return type for bulk transformation retrieval
type TransformationCollection =
    Result<Vec<(String, Box<dyn TransformationDefinition>)>, RegistryError>;

/// Apply a pure `f64` kernel to every value of `column` cast to `Float64`.
///
/// The kernel runs over the value buffer (`apply_values`) and the input validity
/// mask is reused, so nulls stay null without per-row `Option` dispatch.
fn map_float64_values<F>(column: &str, kernel: F) -> Expr
where
    F: Fn(f64) -> f64 + Copy + Send + Sync + 'static,
{
    col(column).strict_cast(DataType::Float64).map(
        move |s| Ok(s.f64()?.apply_values(kernel).into_column()),
        |_, _| Ok(Field::new("".into(), DataType::Float64)),
    )
}

/// Apply an `f64` kernel to float columns while leaving integer columns unchanged.
///
/// Rounding an integer never changes it, and casting through `Float64` rounds values
/// above 2^53 (for example `9007199254740993` becomes `9007199254740992`). The strict
/// float cast is still applied to every non-integer column, so text keeps the existing
/// conversion error.
fn map_float64_values_preserving_integers<F>(column: &str, kernel: F) -> Expr
where
    F: Fn(f64) -> f64 + Copy + Send + Sync + 'static,
{
    col(column).map(
        move |s| {
            if s.dtype().is_integer() {
                return Ok(s);
            }
            let cast = s.as_materialized_series().strict_cast(&DataType::Float64)?;
            Ok(cast.f64()?.apply_values(kernel).into_column())
        },
        |_, field| {
            let dtype = if field.dtype().is_integer() {
                field.dtype().clone()
            } else {
                DataType::Float64
            };
            Ok(Field::new(field.name().clone(), dtype))
        },
    )
}

/// Logarithm bases whose libm routine is exact on powers of the base.
const NATURAL_BASE: f64 = std::f64::consts::E;
const COMMON_BASE: f64 = 10.0;
const BINARY_BASE: f64 = 2.0;

/// Most decimal places `Round` accepts, matching the documented 0 through 10 range.
///
/// Past it `x * 10^decimals` leaves the range where an `f64` keeps fractional digits, so
/// rounding stops rounding: it adds representation noise (`1.234` becomes
/// `1.2340000000000002` at 99 places) and, once the factor overflows to infinity, turns
/// every value into NaN (400 places).
const MAX_ROUND_DECIMALS: u32 = 10;

/// The libm routine that is exact on powers of `base`, when there is one.
///
/// The change-of-base quotient is not: `ln(1000) / ln(10)` is `2.9999999999999996`,
/// while `log10(1000)` is exactly `3.0`.
fn exact_log_routine(base: f64) -> Option<fn(f64) -> f64> {
    if base == NATURAL_BASE {
        Some(f64::ln)
    } else if base == COMMON_BASE {
        Some(f64::log10)
    } else if base == BINARY_BASE {
        Some(f64::log2)
    } else {
        None
    }
}

// Simple transformations with no parameters

/// Absolute value with a checked signed-integer path.
///
/// Polars' negation wraps `i64::MIN` (and the other signed minima), silently leaving a
/// negative value after `Abs`. Map the result once and fail the column when an integer
/// value is still negative; floats, unsigned integers, and textual columns are unchanged.
fn checked_abs(column: &str) -> Expr {
    let name = column.to_string();
    when(col(column).lt(lit(0)))
        .then(col(column) * lit(-1))
        .otherwise(col(column))
        .map(
            move |column| {
                let overflowed = if column.dtype() == &DataType::Int128 {
                    column
                        .i128()?
                        .iter()
                        .flatten()
                        .any(|value| value < 0)
                } else if matches!(
                    column.dtype(),
                    DataType::Int8 | DataType::Int16 | DataType::Int32 | DataType::Int64
                ) {
                    let widened = column.cast(&DataType::Int64)?;
                    let values = widened.i64()?;
                    let overflowed = values.iter().flatten().any(|value| value < 0);
                    overflowed
                } else {
                    false
                };
                if overflowed {
                    return Err(PolarsError::ComputeError(
                        format!(
                            "Abs cannot represent the minimum signed integer in column '{name}'; cast the column to Float64 first"
                        )
                        .into(),
                    ));
                }
                Ok(column)
            },
            |_, field| Ok(field.clone()),
        )
}

transformation! {
    "Abs", Numeric, "Calculate absolute value of numbers",
    params: [],
    execute: |args| {
        Ok(checked_abs(&args.column))
    },
    examples: [
        input: "-5.5" => output: "5.5", desc: "Get absolute value",
        input: "-42" => output: "42", desc: "Integer absolute value"
    ]
}

transformation! {
    "Floor", Numeric, "Round down to the nearest integer",
    params: [],
    execute: |args| {
        Ok(map_float64_values_preserving_integers(
            &args.column,
            f64::floor,
        ))
    },
    examples: [
        input: "3.7" => output: "3.0", desc: "Round down decimal",
        input: "3.1" => output: "3.0", desc: "Round down small decimal"
    ]
}

transformation! {
    "Ceil", Numeric, "Round up to the nearest integer",
    params: [],
    execute: |args| {
        Ok(map_float64_values_preserving_integers(
            &args.column,
            f64::ceil,
        ))
    },
    examples: [
        input: "3.1" => output: "4.0", desc: "Round up decimal",
        input: "3.0" => output: "3.0", desc: "No change for integers"
    ]
}

transformation! {
    "Sqrt", Numeric, "Calculate square root of numbers",
    params: [],
    execute: |args| {
        // Native `sqrt` yields the platform NaN (sign bit set on x86) for negative inputs
        // and propagates NaN payloads; this kernel keeps the canonical `f64::NAN` output.
        Ok(map_float64_values(&args.column, |x| if x >= 0.0 { x.sqrt() } else { f64::NAN }))
    },
    examples: [
        input: "9.0" => output: "3.0", desc: "Square root of 9",
        input: "16.0" => output: "4.0", desc: "Square root of 16"
    ]
}

// Parameterized transformations

transformation! {
    "Round", Numeric, "Round numbers to specified decimal places",
    params: [
        "decimals": Integer = 2, hint: NumberInput, desc: "Number of decimal places"
    ],
    execute: |args, decimals| {
        if decimals > MAX_ROUND_DECIMALS {
            return Err(SchemaError::InvalidParameterValue {
                parameter: "decimals".to_string(),
                value: decimals.to_string(),
                reason: format!("must be an integer from 0 through {MAX_ROUND_DECIMALS}"),
            });
        }
        if decimals == 0 {
            // Polars' zero-decimal kernel applies `f64::round` to every value, which is
            // exactly `(x * 1.0).round() / 1.0`.
            return Ok(map_float64_values_preserving_integers(
                &args.column,
                f64::round,
            ));
        }
        // Polars' scaled kernel returns the input when the scaled result is not finite,
        // while this formula overflows to infinity; keep the formula as a value kernel.
        let factor = 10_f64.powi(decimals as i32);
        Ok(map_float64_values_preserving_integers(
            &args.column,
            move |x| (x * factor).round() / factor,
        ))
    },
    examples: [
        input: "3.14159", params: {"decimals": "2"} => output: "3.14", desc: "Round to 2 decimal places",
        input: "3.14159", params: {"decimals": "0"} => output: "3", desc: "Round to integer"
    ]
}

transformation! {
    "Add", Numeric, "Add a constant value to numbers",
    params: [
        "value": Number, hint: NumberInput, desc: "Value to add"
    ],
    execute: |args, value| {
        Ok(col(&args.column).strict_cast(DataType::Float64) + lit(value))
    },
    examples: [
        input: "5.0", params: {"value": "3.0"} => output: "8.0", desc: "Add 3 to 5",
        input: "10.5", params: {"value": "2.5"} => output: "13.0", desc: "Add 2.5 to 10.5"
    ]
}

transformation! {
    "Subtract", Numeric, "Subtract a constant value from numbers",
    params: [
        "value": Number, hint: NumberInput, desc: "Value to subtract"
    ],
    execute: |args, value| {
        Ok(col(&args.column).strict_cast(DataType::Float64) - lit(value))
    },
    examples: [
        input: "10.0", params: {"value": "3.0"} => output: "7.0", desc: "Subtract 3 from 10",
        input: "5.5", params: {"value": "2.5"} => output: "3.0", desc: "Subtract 2.5 from 5.5"
    ]
}

transformation! {
    "Multiply", Numeric, "Multiply numbers by a constant value",
    params: [
        "value": Number, hint: NumberInput, desc: "Value to multiply by"
    ],
    execute: |args, value| {
        Ok(col(&args.column).strict_cast(DataType::Float64) * lit(value))
    },
    examples: [
        input: "5.0", params: {"value": "2.0"} => output: "10.0", desc: "Multiply by 2",
        input: "3.5", params: {"value": "3.0"} => output: "10.5", desc: "Multiply by 3"
    ]
}

transformation! {
    "Divide", Numeric, "Divide numbers by a constant value",
    params: [
        "value": Number, hint: NumberInput, desc: "Value to divide by"
    ],
    execute: |args, value| {
        if value == 0.0 {
            return Err(SchemaError::InvalidParameterValue {
                parameter: "value".to_string(),
                value: value.to_string(),
                reason: "cannot divide by zero".to_string(),
            });
        }
        Ok(col(&args.column).strict_cast(DataType::Float64) / lit(value))
    },
    examples: [
        input: "10.0", params: {"value": "2.0"} => output: "5.0", desc: "Divide by 2",
        input: "15.0", params: {"value": "3.0"} => output: "5.0", desc: "Divide by 3"
    ]
}

transformation! {
    "Power", Numeric, "Raise numbers to a specified power",
    params: [
        "exponent": Number, hint: NumberInput, desc: "Exponent to raise to"
    ],
    execute: |args, exponent| {
        // Native `pow` specializes exponents 0.5, 1 and small integers (sqrt and repeated
        // multiplication), which is not bit-identical to `f64::powf`.
        Ok(map_float64_values(&args.column, move |x| x.powf(exponent)))
    },
    examples: [
        input: "2.0", params: {"exponent": "3.0"} => output: "8.0", desc: "2 to the power of 3",
        input: "5.0", params: {"exponent": "2.0"} => output: "25.0", desc: "5 squared"
    ]
}

transformation! {
    "Log", Numeric, "Calculate logarithm of numbers (natural logarithm unless a base is given)",
    params: [
        "base": Number = 2.718281828459045, hint: NumberInput, desc: "Logarithm base as a number (the default value is e)"
    ],
    execute: |args, base| {
        if !base.is_finite() {
            return Err(SchemaError::InvalidParameterValue {
                parameter: "base".to_string(),
                value: base.to_string(),
                reason: "must be finite".to_string(),
            });
        }
        if base <= 0.0 || base == 1.0 {
            return Err(SchemaError::InvalidParameterValue {
                parameter: "base".to_string(),
                value: base.to_string(),
                reason: "base must be positive and not equal to 1".to_string(),
            });
        }

        // Polars' `log` feature is not enabled for this crate.
        let ln_base = base.ln();
        let exact = exact_log_routine(base);
        Ok(map_float64_values(&args.column, move |x| {
            if x > 0.0 {
                exact.map_or_else(|| x.ln() / ln_base, |routine| routine(x))
            } else {
                f64::NAN
            }
        }))
    },
    examples: [
        input: "2.718281828459045" => output: "1.0", desc: "Natural log of e when no base is given",
        input: "100.0", params: {"base": "10.0"} => output: "2.0", desc: "Log base 10 of 100",
        input: "8.0", params: {"base": "2.0"} => output: "3.0", desc: "Log base 2 of 8"
    ]
}

transformation! {
    "Mod", Numeric, "Calculate modulo (remainder) of division",
    params: [
        "divisor": Number, hint: NumberInput, desc: "Divisor for modulo operation"
    ],
    execute: |args, divisor| {
        if divisor == 0.0 {
            return Err(SchemaError::InvalidParameterValue {
                parameter: "divisor".to_string(),
                value: divisor.to_string(),
                reason: "divisor cannot be zero".to_string(),
            });
        }

        // Rust `%` is a truncated remainder; Polars float modulo is floored.
        Ok(map_float64_values(&args.column, move |x| x % divisor))
    },
    examples: [
        input: "10.0", params: {"divisor": "3.0"} => output: "1.0", desc: "10 mod 3 = 1",
        input: "15.0", params: {"divisor": "4.0"} => output: "3.0", desc: "15 mod 4 = 3"
    ]
}

/// Build all macro-based numeric transformations in deterministic registration order.
pub fn numeric_macro_transformations() -> Vec<(&'static str, Box<dyn TransformationDefinition>)> {
    vec![
        ("Abs", Box::new(AbsTransformation)),
        ("Floor", Box::new(FloorTransformation)),
        ("Ceil", Box::new(CeilTransformation)),
        ("Sqrt", Box::new(SqrtTransformation)),
        ("Round", Box::new(RoundTransformation)),
        ("Add", Box::new(AddTransformation)),
        ("Subtract", Box::new(SubtractTransformation)),
        ("Multiply", Box::new(MultiplyTransformation)),
        ("Divide", Box::new(DivideTransformation)),
        ("Power", Box::new(PowerTransformation)),
        ("Log", Box::new(LogTransformation)),
        ("Mod", Box::new(ModTransformation)),
    ]
}

/// Get all numeric transformations for WASM registry
/// This function is used by the WASM registry to avoid global state
pub fn get_all_numeric_transformations() -> TransformationCollection {
    let transformations: Vec<(String, Box<dyn TransformationDefinition>)> = vec![
        // Simple transformations (no parameters)
        ("Abs".to_string(), Box::new(AbsTransformation)),
        ("Floor".to_string(), Box::new(FloorTransformation)),
        ("Ceil".to_string(), Box::new(CeilTransformation)),
        ("Sqrt".to_string(), Box::new(SqrtTransformation)),
        // Parameterized transformations
        ("Round".to_string(), Box::new(RoundTransformation)),
        ("Add".to_string(), Box::new(AddTransformation)),
        ("Subtract".to_string(), Box::new(SubtractTransformation)),
        ("Multiply".to_string(), Box::new(MultiplyTransformation)),
        ("Divide".to_string(), Box::new(DivideTransformation)),
        ("Power".to_string(), Box::new(PowerTransformation)),
        ("Log".to_string(), Box::new(LogTransformation)),
        ("Mod".to_string(), Box::new(ModTransformation)),
    ];

    Ok(transformations)
}
