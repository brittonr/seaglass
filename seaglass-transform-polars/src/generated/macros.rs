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

// Simple transformations with no parameters

transformation! {
    "Abs", Numeric, "Calculate absolute value of numbers",
    params: [],
    execute: |args| {
        // abs() method might not be available on Expr, using manual implementation
        Ok(when(col(&args.column).lt(lit(0)))
            .then(col(&args.column) * lit(-1))
            .otherwise(col(&args.column)))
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
        Ok(col(&args.column).cast(DataType::Float64)
            .map(|s| {
                let chunked_array = s.f64()?;
                let result = chunked_array.apply(|v| v.map(|x| x.floor()));
                Ok(result.into_column())
            }, |_, _| Ok(Field::new("".into(), DataType::Float64))))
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
        Ok(col(&args.column).cast(DataType::Float64)
            .map(|s| {
                let chunked_array = s.f64()?;
                let result = chunked_array.apply(|v| v.map(|x| x.ceil()));
                Ok(result.into_column())
            }, |_, _| Ok(Field::new("".into(), DataType::Float64))))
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
        Ok(col(&args.column).cast(DataType::Float64)
            .map(|s| {
                let chunked_array = s.f64()?;
                let result = chunked_array.apply(|v| v.map(|x| if x >= 0.0 { x.sqrt() } else { f64::NAN }));
                Ok(result.into_column())
            }, |_, _| Ok(Field::new("".into(), DataType::Float64))))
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
        let factor = 10_f64.powi(decimals as i32);
        Ok(col(&args.column).cast(DataType::Float64)
            .map(move |s| {
                let chunked_array = s.f64()?;
                let result = chunked_array.apply(|v| v.map(|x| (x * factor).round() / factor));
                Ok(result.into_column())
            }, |_, _| Ok(Field::new("".into(), DataType::Float64))))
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
        Ok(col(&args.column).cast(DataType::Float64) + lit(value))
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
        Ok(col(&args.column).cast(DataType::Float64) - lit(value))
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
        Ok(col(&args.column).cast(DataType::Float64) * lit(value))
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
        Ok(col(&args.column).cast(DataType::Float64) / lit(value))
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
        Ok(col(&args.column).cast(DataType::Float64)
            .map(move |s| {
                let chunked_array = s.f64()?;
                let result = chunked_array.apply(|v| v.map(|x| x.powf(exponent)));
                Ok(result.into_column())
            }, |_, _| Ok(Field::new("".into(), DataType::Float64))))
    },
    examples: [
        input: "2.0", params: {"exponent": "3.0"} => output: "8.0", desc: "2 to the power of 3",
        input: "5.0", params: {"exponent": "2.0"} => output: "25.0", desc: "5 squared"
    ]
}

transformation! {
    "Log", Numeric, "Calculate logarithm of numbers",
    params: [
        "base": Number = 10.0, hint: NumberInput, desc: "Logarithm base"
    ],
    execute: |args, base| {
        if base <= 0.0 || base == 1.0 {
            return Err(SchemaError::InvalidParameterValue {
                parameter: "base".to_string(),
                value: base.to_string(),
                reason: "base must be positive and not equal to 1".to_string(),
            });
        }

        Ok(col(&args.column).cast(DataType::Float64)
            .map(move |s| {
                let chunked_array = s.f64()?;
                let log_base = base.ln();
                let result = chunked_array.apply(|v| v.map(|x| if x > 0.0 { x.ln() / log_base } else { f64::NAN }));
                Ok(result.into_column())
            }, |_, _| Ok(Field::new("".into(), DataType::Float64))))
    },
    examples: [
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

        Ok(col(&args.column).cast(DataType::Float64)
            .map(move |s| {
                let chunked_array = s.f64()?;
                let result = chunked_array.apply(|v| v.map(|x| x % divisor));
                Ok(result.into_column())
            }, |_, _| Ok(Field::new("".into(), DataType::Float64))))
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
