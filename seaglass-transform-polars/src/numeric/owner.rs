//! Owner API for Polars-backed numeric transformations.
//!
//! This module is the canonical owner path for the numeric implementation
//! family. It remains a Polars backend adapter: each exported transformation
//! implements `TransformationDefinition::execute` by returning a
//! `polars::prelude::Expr`. Compatibility facades may continue to re-export
//! these items, but new numeric backend callers should import through this
//! module.

pub mod advanced {
    //! Owner path for advanced numeric transformations.

    pub use crate::implementations::numeric_ops::advanced::{
        LogTransformation, ModTransformation, PowerTransformation, SqrtTransformation,
    };
}

pub mod arithmetic {
    //! Owner path for arithmetic numeric transformations.

    pub use crate::implementations::numeric_ops::arithmetic::{
        AddTransformation, DivideTransformation, MultiplyTransformation, SubtractTransformation,
    };
}

pub mod basic {
    //! Owner path for basic numeric transformations.

    pub use crate::implementations::numeric_ops::basic::{
        AbsTransformation, CeilTransformation, FloorTransformation, RoundTransformation,
    };
}

pub mod common {
    //! Owner path for numeric parameter and example helpers.

    pub use crate::implementations::numeric_ops::common::{
        create_numeric_example, create_simple_numeric_example, parse_non_zero_numeric_value_param,
        parse_numeric_param, parse_positive_integer_param, parse_required_numeric_value_param,
        validate_non_zero_numeric_value_param, validate_numeric_param_non_zero,
        validate_required_numeric_param, validate_required_numeric_value_param,
        validate_required_positive_integer_param, NumericExample, NumericValueParam,
        NumericValueParamError, SimpleNumericExample, PARAM_BASE, PARAM_DECIMALS, PARAM_DIVISOR,
        PARAM_EXPONENT, PARAM_VALUE,
    };
}

pub use crate::implementations::numeric_ops::numeric_transformations;
pub use advanced::{LogTransformation, ModTransformation, PowerTransformation, SqrtTransformation};
pub use arithmetic::{
    AddTransformation, DivideTransformation, MultiplyTransformation, SubtractTransformation,
};
pub use basic::{AbsTransformation, CeilTransformation, FloorTransformation, RoundTransformation};
