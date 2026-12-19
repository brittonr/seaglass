#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Equivalence guards for numeric kernels and regression guards for regex replacement.
//!
//! Each numeric transformation is compared against the per-row `Option` closure it
//! replaced. Nulls and NaN positions must match exactly; every other value must match
//! bit for bit (including the sign of zero) and keep the `Float64` output dtype.

use std::collections::HashMap;
use std::sync::{Arc, Once};

use polars::prelude::*;
use seaglass_transform_polars::implementations::regex_ops::RegexReplaceTransformation;
use seaglass_transform_polars::registry::{
    ArcTransformation, RegistryError, set_transformation_lookup,
};

fn test_transformation_lookup(
    name: &str,
) -> Result<Option<ArcTransformation>, RegistryError> {
    if name == "Round" {
        Ok(Some(Arc::new(RoundTransformation)))
    } else {
        Ok(None)
    }
}

static TEST_LOOKUP: Once = Once::new();

use seaglass_transform_polars::implementations::branches::ConditionalTransformTransformation;
use seaglass_transform_polars::implementations::data_ops::{
    AggregateTransformation, ComputedColumnTransformation, CountTransformation,
    GroupByTransformation, SqlQueryTransformation, SumTransformation,
    ValueMapExprTransformation,
};
use seaglass_transform_polars::implementations::datetime_ops::{
    AddDaysTransformation, DateDiffTransformation, ExtractYearTransformation,
    FormatDateTransformation, ParseDateTransformation, ToDateTransformation,
    ToDateTimeTransformation,
};
use seaglass_transform_polars::implementations::string_ops::{
    ConcatenateTransformation, ContainsTransformation, LengthTransformation, PadLeftTransformation,
    ReplaceTransformation, SplitTransformation, SubstringTransformation,
};
use seaglass_transform_polars::implementations::type_ops::{
    ToBooleanTransformation, ToFloatTransformation, ToIntTransformation,
};
use seaglass_transform_polars::numeric_macro_registry::{
    AddTransformation, CeilTransformation, DivideTransformation, FloorTransformation,
    LogTransformation, ModTransformation, PowerTransformation, RoundTransformation,
    SqrtTransformation,
};
use seaglass_transform_polars::numeric_owner::{
    AddTransformation as OwnerAddTransformation, CeilTransformation as OwnerCeilTransformation,
    DivideTransformation as OwnerDivideTransformation,
    FloorTransformation as OwnerFloorTransformation,
    LogTransformation as OwnerLogTransformation, ModTransformation as OwnerModTransformation,
    PowerTransformation as OwnerPowerTransformation,
    RoundTransformation as OwnerRoundTransformation,
};
use seaglass_transform_polars::{TransformationArgs, TransformationDefinition};

const VALUE_COLUMN: &str = "value";
const TEXT_COLUMN: &str = "text";
const LEGACY_COLUMN: &str = "legacy";
const CURRENT_COLUMN: &str = "current";
const PARAM_DECIMALS: &str = "decimals";
const PARAM_EXPONENT: &str = "exponent";
const PARAM_BASE: &str = "base";
const PARAM_DIVISOR: &str = "divisor";
const PARAM_PATTERN: &str = "pattern";
const PARAM_REPLACEMENT: &str = "replacement";
const ROUND_DECIMALS: [u32; 3] = [0, 1, 2];
const OWNER_ROUND_DECIMALS: [u32; 2] = [1, 2];
const POWER_EXPONENTS: [f64; 7] = [0.0, 0.5, 1.0, 2.0, 3.0, -1.0, 1.5];
const LOG_BASES: [f64; 3] = [10.0, 2.0, std::f64::consts::E];
const OTHER_LOG_BASES: [f64; 3] = [3.0, 0.5, 7.25];
const MOD_DIVISORS: [f64; 3] = [3.0, -2.5, 0.75];
/// Nulls, NaN, infinities, signed zeros, `.5` rounding boundaries, values whose
/// scaled form overflows, and magnitudes at the edge of `f64` integer precision.
const EDGE_VALUES: &[Option<f64>] = &[
    None,
    Some(f64::NAN),
    Some(f64::INFINITY),
    Some(f64::NEG_INFINITY),
    Some(0.0),
    Some(-0.0),
    Some(0.5),
    Some(-0.5),
    Some(1.5),
    Some(-1.5),
    Some(2.5),
    Some(-2.5),
    Some(0.125),
    Some(-0.125),
    Some(0.115),
    Some(1.005),
    Some(2.675),
    Some(-2.675),
    Some(3.7),
    Some(-3.7),
    Some(16.0),
    Some(-7.25),
    Some(4_503_599_627_370_497.0),
    Some(1.0e15 + 0.5),
    Some(1.0e300),
    Some(-1.0e300),
    Some(1.7e308),
    Some(f64::MAX),
    Some(f64::MIN),
    Some(f64::MIN_POSITIVE),
    Some(5.0e-324),
];
const DIGITS_PATTERN: &str = r"\d+";
const DIGITS_REPLACEMENT: &str = "#";
const SWAP_PATTERN: &str = r"(\d{3})-(\d{4})";
const SWAP_REPLACEMENT: &str = "$2-$1";
const TEXT_VALUES: &[Option<&str>] = &[Some("a1b22c"), Some("no digits"), None, Some("555-1234")];
const DIGITS_EXPECTED: &[Option<&str>] = &[Some("a#b#c"), Some("no digits"), None, Some("#-#")];
const SWAP_EXPECTED: &[Option<&str>] = &[Some("a1b22c"), Some("no digits"), None, Some("1234-555")];

/// Comparable view of one `Float64` cell: NaN payloads and signs are not part of the
/// contract, every other value is compared by its exact bit pattern.
#[derive(Debug, PartialEq, Eq)]
enum FloatCell {
    Null,
    NotANumber,
    Bits(u64),
}

#[test]
fn floor_ceil_and_sqrt_match_legacy_closures() -> Result<(), String> {
    assert_matches_legacy(
        "Floor",
        &FloorTransformation,
        &[],
        legacy_kernel(f64::floor),
    )?;
    assert_matches_legacy("Ceil", &CeilTransformation, &[], legacy_kernel(f64::ceil))?;
    assert_matches_legacy(
        "Sqrt",
        &SqrtTransformation,
        &[],
        legacy_kernel(|x| if x >= 0.0 { x.sqrt() } else { f64::NAN }),
    )
}

#[test]
fn owner_log_and_round_reject_extra_params() {
    for (name, transformation, parameter, value) in [
        (
            "owner Log",
            &OwnerLogTransformation as &dyn TransformationDefinition,
            PARAM_BASE,
            "10",
        ),
        (
            "owner Round",
            &OwnerRoundTransformation as &dyn TransformationDefinition,
            PARAM_DECIMALS,
            "2",
        ),
    ] {
        let params = HashMap::from([
            (parameter.to_string(), value.to_string()),
            ("bogus".to_string(), "1".to_string()),
        ]);
        let error = transformation
            .validate_params(&params)
            .expect_err("extra parameters are rejected");
        assert!(error.to_string().contains("bogus"), "{name}: {error}");
    }
}

#[test]
fn parameterized_transformations_reject_extra_params() {
    let params = HashMap::from([
        (PARAM_DECIMALS.to_string(), "2".to_string()),
        ("bogus".to_string(), "1".to_string()),
    ]);
    let error = RoundTransformation
        .validate_params(&params)
        .expect_err("extra parameters are rejected");
    assert!(error.to_string().contains("bogus"), "{error}");
}

#[test]
fn parameterless_transformations_reject_extra_params() {
    let params = HashMap::from([("bogus".to_string(), "1".to_string())]);
    for (name, transformation) in [
        ("Floor", &FloorTransformation as &dyn TransformationDefinition),
        ("Ceil", &CeilTransformation as &dyn TransformationDefinition),
        ("Sqrt", &SqrtTransformation as &dyn TransformationDefinition),
        ("owner Floor", &OwnerFloorTransformation as &dyn TransformationDefinition),
        ("owner Ceil", &OwnerCeilTransformation as &dyn TransformationDefinition),
    ] {
        let error = match transformation.validate_params(&params) {
            Ok(()) => panic!("{name} accepted extra params"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("bogus"), "{name}: {error}");
    }
}

#[test]
fn owner_round_validate_params_enforces_the_upper_bound() {
    let params = HashMap::from([(PARAM_DECIMALS.to_string(), "11".to_string())]);
    let error = OwnerRoundTransformation
        .validate_params(&params)
        .expect_err("11 decimal places exceed the supported range");
    assert!(
        error.to_string().contains("0 through 10"),
        "{error}"
    );
}

#[test]
fn owner_power_and_mod_validate_params_refuse_non_finite_values() {
    for (transformation, parameter) in [
        (&OwnerPowerTransformation as &dyn TransformationDefinition, PARAM_EXPONENT),
        (&OwnerModTransformation as &dyn TransformationDefinition, PARAM_DIVISOR),
    ] {
        for value in ["NaN", "1e400"] {
            let params = HashMap::from([(parameter.to_string(), value.to_string())]);
            let error = transformation
                .validate_params(&params)
                .expect_err("a non-finite numeric parameter is invalid");
            assert!(error.to_string().contains("must be finite"), "{parameter} {value}: {error}");
        }
    }
}

#[test]
fn owner_log_validate_params_refuses_non_finite_bases() {
    for base in ["NaN", "1e400"] {
        let params = HashMap::from([(PARAM_BASE.to_string(), base.to_string())]);
        let error = OwnerLogTransformation
            .validate_params(&params)
            .expect_err("a non-finite logarithm base is invalid");
        assert!(error.to_string().contains("must be finite"), "{base}: {error}");
    }
}

#[test]
fn log_refuses_non_finite_bases() {
    for base in ["NaN", "1e400"] {
        let error = LogTransformation
            .execute(&args(VALUE_COLUMN, &[(PARAM_BASE, base.to_string())]))
            .expect_err("a non-finite logarithm base is invalid");
        assert!(
            error.to_string().contains("must be finite"),
            "{base}: {error}"
        );
        let params = HashMap::from([(PARAM_BASE.to_string(), base.to_string())]);
        let validation = LogTransformation
            .validate_params(&params)
            .expect_err("validation also refuses a non-finite base");
        assert!(
            validation.to_string().contains("must be finite"),
            "{base}: {validation}"
        );
    }
}

#[test]
fn log_refuses_the_letter_e_as_a_base() {
    for base in ["e", ""] {
        let params = HashMap::from([(PARAM_BASE.to_string(), base.to_string())]);
        let validation = LogTransformation
            .validate_params(&params)
            .expect_err("an explicit logarithm base must be numeric");
        assert!(
            validation.to_string().contains("must be a valid number"),
            "{base:?}: {validation}"
        );
        let execution = LogTransformation
            .execute(&args(VALUE_COLUMN, &[(PARAM_BASE, base.to_string())]))
            .expect_err("execution also refuses a non-numeric base");
        assert!(
            execution.to_string().contains("must be a valid number"),
            "{base:?}: {execution}"
        );
    }

    LogTransformation
        .validate_params(&HashMap::from([(
            PARAM_BASE.to_string(),
            std::f64::consts::E.to_string(),
        )]))
        .expect("e's numeric value is a valid base");
}

#[test]
fn round_matches_legacy_scaled_formula() -> Result<(), String> {
    for decimals in ROUND_DECIMALS {
        let factor = 10_f64.powi(i32::try_from(decimals).map_err(|e| e.to_string())?);
        assert_matches_legacy(
            &format!("Round decimals={decimals}"),
            &RoundTransformation,
            &[(PARAM_DECIMALS, decimals.to_string())],
            legacy_kernel(move |x| (x * factor).round() / factor),
        )?;
    }
    let default_factor = 100.0;
    assert_matches_legacy(
        "Round default decimals",
        &RoundTransformation,
        &[],
        legacy_kernel(move |x| (x * default_factor).round() / default_factor),
    )
}

#[test]
fn power_and_mod_match_legacy_closures() -> Result<(), String> {
    for exponent in POWER_EXPONENTS {
        assert_matches_legacy(
            &format!("Power exponent={exponent}"),
            &PowerTransformation,
            &[(PARAM_EXPONENT, exponent.to_string())],
            legacy_kernel(move |x| x.powf(exponent)),
        )?;
    }
    for divisor in MOD_DIVISORS {
        assert_matches_legacy(
            &format!("Mod divisor={divisor}"),
            &ModTransformation,
            &[(PARAM_DIVISOR, divisor.to_string())],
            legacy_kernel(move |x| x % divisor),
        )?;
    }
    Ok(())
}

#[test]
fn log_matches_exact_libm_routines_for_common_bases() -> Result<(), String> {
    // Omitting the base means the natural logarithm. Bases e, 10, and 2 use the libm
    // routine that is exact on powers of the base instead of a change-of-base quotient.
    let routines: [(Option<f64>, fn(f64) -> f64); 4] = [
        (None, f64::ln),
        (Some(std::f64::consts::E), f64::ln),
        (Some(10.0), f64::log10),
        (Some(2.0), f64::log2),
    ];
    for (base, routine) in routines {
        let params: Vec<(&str, String)> = base
            .map(|value| (PARAM_BASE, value.to_string()))
            .into_iter()
            .collect();
        assert_matches_legacy(
            &format!("Log base={base:?}"),
            &LogTransformation,
            &params,
            legacy_kernel(move |x| if x > 0.0 { routine(x) } else { f64::NAN }),
        )?;
    }
    Ok(())
}

#[test]
fn log_matches_change_of_base_quotient_for_other_bases() -> Result<(), String> {
    for base in OTHER_LOG_BASES {
        let log_base = base.ln();
        assert_matches_legacy(
            &format!("Log base={base}"),
            &LogTransformation,
            &[(PARAM_BASE, base.to_string())],
            legacy_kernel(move |x| if x > 0.0 { x.ln() / log_base } else { f64::NAN }),
        )?;
    }
    Ok(())
}

#[test]
fn log_is_exact_on_powers_of_the_base() -> Result<(), String> {
    // ln(1000) / ln(10) is 2.9999999999999996, so floor(log10(n)) + 1 would undercount digits.
    assert_eq!(
        log_of(Some("10"), &[1.0, 10.0, 1000.0, 1.0e15])?,
        [0.0, 1.0, 3.0, 15.0]
    );
    assert_eq!(
        log_of(Some("2"), &[0.125, 1.0, 1024.0, 4_503_599_627_370_496.0])?,
        [-3.0, 0.0, 10.0, 52.0]
    );
    assert_eq!(log_of(None, &[1.0, std::f64::consts::E])?, [0.0, 1.0]);
    Ok(())
}

#[test]
fn owner_numeric_kernels_match_legacy_closures() -> Result<(), String> {
    assert_matches_legacy(
        "owner Floor",
        &OwnerFloorTransformation,
        &[],
        legacy_kernel(f64::floor),
    )?;
    assert_matches_legacy(
        "owner Ceil",
        &OwnerCeilTransformation,
        &[],
        legacy_kernel(f64::ceil),
    )?;
    assert_matches_legacy(
        "owner Log e",
        &OwnerLogTransformation,
        &[],
        legacy_kernel(f64::ln),
    )?;
    for base in LOG_BASES {
        assert_matches_legacy(
            &format!("owner Log base={base}"),
            &OwnerLogTransformation,
            &[(PARAM_BASE, base.to_string())],
            legacy_kernel(move |x| x.log(base)),
        )?;
    }
    for decimals in OWNER_ROUND_DECIMALS {
        let factor = 10_f64.powi(i32::try_from(decimals).map_err(|e| e.to_string())?);
        assert_matches_legacy(
            &format!("owner Round decimals={decimals}"),
            &OwnerRoundTransformation,
            &[(PARAM_DECIMALS, decimals.to_string())],
            legacy_kernel(move |x| (x * factor).round() / factor),
        )?;
    }
    Ok(())
}

#[test]
fn regex_replace_matches_regex_pattern_not_literal_text() -> Result<(), String> {
    assert_eq!(
        regex_replace(DIGITS_PATTERN, DIGITS_REPLACEMENT)?,
        DIGITS_EXPECTED
            .iter()
            .map(|value| value.map(str::to_string))
            .collect::<Vec<_>>()
    );
    Ok(())
}

#[test]
fn regex_replace_expands_capture_group_references() -> Result<(), String> {
    assert_eq!(
        regex_replace(SWAP_PATTERN, SWAP_REPLACEMENT)?,
        SWAP_EXPECTED
            .iter()
            .map(|value| value.map(str::to_string))
            .collect::<Vec<_>>()
    );
    Ok(())
}

/// Rebuild the replaced per-row `Option` closure shape for one `f64` kernel.
fn legacy_kernel<F>(kernel: F) -> Expr
where
    F: Fn(f64) -> f64 + Copy + Send + Sync + 'static,
{
    col(VALUE_COLUMN).cast(DataType::Float64).map(
        move |s| Ok(s.f64()?.apply(move |value| value.map(kernel)).into_column()),
        |_, _| Ok(Field::new("".into(), DataType::Float64)),
    )
}

fn assert_matches_legacy(
    label: &str,
    transformation: &dyn TransformationDefinition,
    params: &[(&str, String)],
    legacy: Expr,
) -> Result<(), String> {
    let current = transformation
        .execute(&args(VALUE_COLUMN, params))
        .map_err(|error| format!("{label}: {error}"))?;
    let frame = df! { VALUE_COLUMN => EDGE_VALUES }
        .map_err(|error| error.to_string())?
        .lazy()
        .select([legacy.alias(LEGACY_COLUMN), current.alias(CURRENT_COLUMN)])
        .collect()
        .map_err(|error| format!("{label}: {error}"))?;
    let legacy_column = frame
        .column(LEGACY_COLUMN)
        .map_err(|error| error.to_string())?;
    let current_column = frame
        .column(CURRENT_COLUMN)
        .map_err(|error| error.to_string())?;

    assert_eq!(
        current_column.dtype(),
        &DataType::Float64,
        "{label}: output dtype"
    );
    assert_eq!(
        float_cells(current_column)?,
        float_cells(legacy_column)?,
        "{label}: values"
    );
    Ok(())
}

fn float_cells(column: &Column) -> Result<Vec<FloatCell>, String> {
    let values = column.f64().map_err(|error| error.to_string())?;
    Ok(values
        .iter()
        .map(|value| match value {
            None => FloatCell::Null,
            Some(number) if number.is_nan() => FloatCell::NotANumber,
            Some(number) => FloatCell::Bits(number.to_bits()),
        })
        .collect())
}

/// Run `Log` over `values`, with `base` as the optional `base` parameter.
fn log_of(base: Option<&str>, values: &[f64]) -> Result<Vec<f64>, String> {
    let params: Vec<(&str, String)> = base
        .map(|value| (PARAM_BASE, value.to_string()))
        .into_iter()
        .collect();
    let expr = LogTransformation
        .execute(&args(VALUE_COLUMN, &params))
        .map_err(|error| error.to_string())?;
    let frame = df! { VALUE_COLUMN => values }
        .map_err(|error| error.to_string())?
        .lazy()
        .select([expr.alias(CURRENT_COLUMN)])
        .collect()
        .map_err(|error| error.to_string())?;
    let column = frame
        .column(CURRENT_COLUMN)
        .and_then(Column::f64)
        .map_err(|error| error.to_string())?;
    Ok(column
        .iter()
        .map(|value| value.unwrap_or(f64::NAN))
        .collect())
}

fn regex_replace(pattern: &str, replacement: &str) -> Result<Vec<Option<String>>, String> {
    let params = [
        (PARAM_PATTERN, pattern.to_string()),
        (PARAM_REPLACEMENT, replacement.to_string()),
    ];
    let expr = RegexReplaceTransformation
        .execute(&args(TEXT_COLUMN, &params))
        .map_err(|error| error.to_string())?;
    let frame = df! { TEXT_COLUMN => TEXT_VALUES }
        .map_err(|error| error.to_string())?
        .lazy()
        .select([expr.alias(CURRENT_COLUMN)])
        .collect()
        .map_err(|error| error.to_string())?;
    let values = frame
        .column(CURRENT_COLUMN)
        .and_then(Column::str)
        .map_err(|error| error.to_string())?;
    Ok(values
        .iter()
        .map(|value| value.map(str::to_string))
        .collect())
}

#[test]
fn macro_and_owner_numeric_paths_reject_the_same_parameters() {
    // The registry runs the macro path and the owner path is the compatibility facade and test
    // oracle; a check that only one of them had (non-finite literals) shipped once.
    let cases: Vec<(&str, Box<dyn TransformationDefinition>, Box<dyn TransformationDefinition>, &str, &str)> = vec![
        (
            "Add non-finite",
            Box::new(AddTransformation),
            Box::new(OwnerAddTransformation),
            "value",
            "NaN",
        ),
        (
            "Divide zero",
            Box::new(DivideTransformation),
            Box::new(OwnerDivideTransformation),
            "value",
            "0",
        ),
        (
            "Mod zero",
            Box::new(ModTransformation),
            Box::new(OwnerModTransformation),
            "divisor",
            "0",
        ),
        (
            "Mod non-finite",
            Box::new(ModTransformation),
            Box::new(OwnerModTransformation),
            "divisor",
            "inf",
        ),
        (
            "Power non-finite",
            Box::new(PowerTransformation),
            Box::new(OwnerPowerTransformation),
            "exponent",
            "NaN",
        ),
        (
            "Log base NaN",
            Box::new(LogTransformation),
            Box::new(OwnerLogTransformation),
            "base",
            "NaN",
        ),
        (
            "Log base inf",
            Box::new(LogTransformation),
            Box::new(OwnerLogTransformation),
            "base",
            "inf",
        ),
        (
            "Log base zero",
            Box::new(LogTransformation),
            Box::new(OwnerLogTransformation),
            "base",
            "0",
        ),
        (
            "Log base one",
            Box::new(LogTransformation),
            Box::new(OwnerLogTransformation),
            "base",
            "1",
        ),
    ];

    for (label, macro_path, owner_path, parameter, literal) in cases {
        let params = [(parameter, literal.to_string())];
        assert!(
            macro_path.execute(&args(VALUE_COLUMN, &params)).is_err(),
            "{label}: the macro path must refuse '{literal}'"
        );
        assert!(
            owner_path.execute(&args(VALUE_COLUMN, &params)).is_err(),
            "{label}: the owner path must refuse '{literal}'"
        );
    }
}

#[test]
fn arithmetic_rejects_non_finite_literals() {
    // `NaN`, `inf`, and an overflowing literal parsed as numbers and poisoned every value.
    for literal in ["NaN", "inf", "-inf", "1e400"] {
        let error = AddTransformation
            .execute(&args(VALUE_COLUMN, &[("value", literal.to_string())]))
            .expect_err("a non-finite literal must be refused");
        assert!(
            error.to_string().contains("must be finite"),
            "{literal}: {error}"
        );
    }
    for literal in ["0", "5", "-2.5", "1e308"] {
        assert!(
            AddTransformation
                .execute(&args(VALUE_COLUMN, &[("value", literal.to_string())]))
                .is_ok(),
            "{literal} is a finite value"
        );
    }
}

fn args(column: &str, params: &[(&str, String)]) -> TransformationArgs {
    TransformationArgs {
        column: column.to_string(),
        params: params
            .iter()
            .map(|(name, value)| ((*name).to_string(), value.clone()))
            .collect::<HashMap<_, _>>(),
        where_clause: None,
    }
}

#[test]
fn temporal_transformations_validate_formats() {
    let invalid = HashMap::from([("format".to_string(), "%Q".to_string())]);
    for (name, transformation) in [
        (
            "ParseDate",
            &ParseDateTransformation as &dyn TransformationDefinition,
        ),
        (
            "FormatDate",
            &FormatDateTransformation as &dyn TransformationDefinition,
        ),
        (
            "ToDate",
            &ToDateTransformation as &dyn TransformationDefinition,
        ),
        (
            "ToDateTime",
            &ToDateTimeTransformation as &dyn TransformationDefinition,
        ),
    ] {
        let error = transformation
            .validate_params(&invalid)
            .expect_err("invalid format is rejected");
        assert!(error.to_string().contains("format"), "{name}: {error}");
    }
}

#[test]
fn date_diff_accepts_padded_iso_text() -> Result<(), String> {
    let frame = df! {
        "start" => &[" 2024-01-15 "],
        "end" => &[" 2024-01-24 "],
    }
    .map_err(|error| error.to_string())?;
    let expr = DateDiffTransformation
        .execute(&args("start", &[("other_column", "end".to_string())]))
        .map_err(|error| error.to_string())?;
    let result = frame
        .lazy()
        .select([expr.alias("days")])
        .collect()
        .map_err(|error| error.to_string())?;
    let days: Vec<Option<i64>> = result
        .column("days")
        .and_then(Column::i64)
        .map_err(|error| error.to_string())?
        .iter()
        .collect();
    assert_eq!(days, vec![Some(9)]);
    Ok(())
}

#[test]
fn to_boolean_rejects_overlapping_spellings() {
    let params = HashMap::from([
        ("true_values".to_string(), "yes".to_string()),
        ("false_values".to_string(), "yes,no".to_string()),
    ]);
    let error = ToBooleanTransformation
        .validate_params(&params)
        .expect_err("overlapping spellings are ambiguous");
    assert!(error.to_string().contains("must not overlap"), "{error}");
    let error = ToBooleanTransformation
        .execute(&args(
            "v",
            &[
                ("true_values", "yes".to_string()),
                ("false_values", "yes,no".to_string()),
            ],
        ))
        .expect_err("execution also refuses overlapping spellings");
    assert!(error.to_string().contains("must not overlap"), "{error}");
}

#[test]
fn column_parameters_reject_blank_and_whole_row_values() {
    for (name, transformation, parameter) in [
        (
            "DateDiff",
            &DateDiffTransformation as &dyn TransformationDefinition,
            "other_column",
        ),
        (
            "Concatenate",
            &ConcatenateTransformation as &dyn TransformationDefinition,
            "other_column",
        ),
    ] {
        for value in [" ", "*"] {
            let params = HashMap::from([(parameter.to_string(), value.to_string())]);
            let error = transformation
                .validate_params(&params)
                .expect_err("invalid column parameter is refused");
            assert!(
                error.to_string().contains(parameter),
                "{name} {value:?}: {error}"
            );
        }
    }
}

#[test]
fn to_boolean_ignores_empty_list_entries() -> Result<(), String> {
    let frame = df! { "v" => &["YES", "", "no"] }.map_err(|error| error.to_string())?;
    let expr = ToBooleanTransformation
        .execute(&args(
            "v",
            &[
                ("true_values", "yes,".to_string()),
                ("false_values", ",no".to_string()),
            ],
        ))
        .map_err(|error| error.to_string())?;
    let result = frame
        .lazy()
        .select([expr.alias("b")])
        .collect()
        .map_err(|error| error.to_string())?;
    let values: Vec<Option<bool>> = result
        .column("b")
        .and_then(Column::bool)
        .map_err(|error| error.to_string())?
        .iter()
        .collect();
    assert_eq!(values, vec![Some(true), None, Some(false)]);
    Ok(())
}

#[test]
fn date_diff_accepts_an_all_null_column() -> Result<(), String> {
    let frame = DataFrame::new(
        2,
        vec![
            Series::full_null("start".into(), 2, &DataType::Null).into_column(),
            Series::full_null("end".into(), 2, &DataType::Null).into_column(),
        ],
    )
    .map_err(|error| error.to_string())?;
    let expr = DateDiffTransformation
        .execute(&args("start", &[("other_column", "end".to_string())]))
        .map_err(|error| error.to_string())?;
    let result = frame
        .lazy()
        .select([expr.alias("days")])
        .collect()
        .map_err(|error| error.to_string())?;
    let days = result.column("days").map_err(|error| error.to_string())?;
    assert_eq!(days.dtype(), &DataType::Int64);
    assert_eq!(days.null_count(), 2);
    Ok(())
}

#[test]
fn temporal_operations_accept_an_all_null_column() -> Result<(), String> {
    let frame = DataFrame::new(
        2,
        vec![Series::full_null("v".into(), 2, &DataType::Null).into_column()],
    )
    .map_err(|error| error.to_string())?;

    let year = ExtractYearTransformation
        .execute(&args("v", &[]))
        .map_err(|error| error.to_string())?;
    let result = frame
        .clone()
        .lazy()
        .select([year.alias("year")])
        .collect()
        .map_err(|error| error.to_string())?;
    let years = result.column("year").map_err(|error| error.to_string())?;
    assert_eq!(years.null_count(), 2);

    let later = AddDaysTransformation
        .execute(&args("v", &[("days", "1".to_string())]))
        .map_err(|error| error.to_string())?;
    let result = frame
        .clone()
        .lazy()
        .select([later.alias("later")])
        .collect()
        .map_err(|error| error.to_string())?;
    let later_days = result.column("later").map_err(|error| error.to_string())?;
    assert!(matches!(later_days.dtype(), DataType::Datetime(_, _)));
    assert_eq!(later_days.null_count(), 2);

    let formatted = FormatDateTransformation
        .execute(&args("v", &[("format", "%Y".to_string())]))
        .map_err(|error| error.to_string())?;
    let result = frame
        .lazy()
        .select([formatted.alias("text")])
        .collect()
        .map_err(|error| error.to_string())?;
    let text = result.column("text").map_err(|error| error.to_string())?;
    assert_eq!(text.dtype(), &DataType::String);
    assert_eq!(text.null_count(), 2);
    Ok(())
}

#[test]
fn date_conversions_accept_an_all_null_column() -> Result<(), String> {
    let frame = DataFrame::new(
        2,
        vec![Series::full_null("v".into(), 2, &DataType::Null).into_column()],
    )
    .map_err(|error| error.to_string())?;

    let date = ToDateTransformation
        .execute(&args("v", &[]))
        .map_err(|error| error.to_string())?;
    let result = frame
        .clone()
        .lazy()
        .select([date.alias("d")])
        .collect()
        .map_err(|error| error.to_string())?;
    let dates = result.column("d").map_err(|error| error.to_string())?;
    assert_eq!(dates.dtype(), &DataType::Date);
    assert_eq!(dates.null_count(), 2);

    let datetime = ToDateTimeTransformation
        .execute(&args("v", &[]))
        .map_err(|error| error.to_string())?;
    let result = frame
        .clone()
        .lazy()
        .select([datetime.alias("d")])
        .collect()
        .map_err(|error| error.to_string())?;
    let datetimes = result.column("d").map_err(|error| error.to_string())?;
    assert!(matches!(datetimes.dtype(), DataType::Datetime(_, _)));
    assert_eq!(datetimes.null_count(), 2);

    let parsed = ParseDateTransformation
        .execute(&args("v", &[("format", "%Y-%m-%d".to_string())]))
        .map_err(|error| error.to_string())?;
    let result = frame
        .lazy()
        .select([parsed.alias("d")])
        .collect()
        .map_err(|error| error.to_string())?;
    let parsed_dates = result.column("d").map_err(|error| error.to_string())?;
    assert_eq!(parsed_dates.dtype(), &DataType::Date);
    assert_eq!(parsed_dates.null_count(), 2);
    Ok(())
}

#[test]
fn conversion_transformations_trim_text_whitespace() -> Result<(), String> {
    let numbers = df! { "v" => &[" 5 ", " 1.5 "] }
        .map_err(|error| error.to_string())?;
    let integer = ToIntTransformation
        .execute(&args("v", &[]))
        .map_err(|error| error.to_string())?;
    let float = ToFloatTransformation
        .execute(&args("v", &[]))
        .map_err(|error| error.to_string())?;
    let result = numbers
        .lazy()
        .select([integer.alias("i"), float.alias("f")])
        .collect()
        .map_err(|error| error.to_string())?;

    let integers: Vec<Option<i64>> = result
        .column("i")
        .and_then(Column::i64)
        .map_err(|error| error.to_string())?
        .iter()
        .collect();
    let floats: Vec<Option<f64>> = result
        .column("f")
        .and_then(Column::f64)
        .map_err(|error| error.to_string())?
        .iter()
        .collect();
    assert_eq!(integers, vec![Some(5), Some(1)]);
    assert_eq!(floats, vec![Some(5.0), Some(1.5)]);

    let dates = df! { "v" => &[" 2024-01-15 "] }
        .map_err(|error| error.to_string())?;
    let date = ToDateTransformation
        .execute(&args("v", &[]))
        .map_err(|error| error.to_string())?;
    let result = dates
        .clone()
        .lazy()
        .select([date.alias("d")])
        .collect()
        .map_err(|error| error.to_string())?;
    assert_eq!(
        result
            .column("d")
            .map_err(|error| error.to_string())?
            .get(0)
            .map_err(|error| error.to_string())?
            .to_string(),
        "2024-01-15"
    );

    let parsed = ParseDateTransformation
        .execute(&args(
            "v",
            &[("format", "%Y-%m-%d".to_string())],
        ))
        .map_err(|error| error.to_string())?;
    let result = dates
        .lazy()
        .select([parsed.alias("d")])
        .collect()
        .map_err(|error| error.to_string())?;
    assert_eq!(
        result
            .column("d")
            .map_err(|error| error.to_string())?
            .get(0)
            .map_err(|error| error.to_string())?
            .to_string(),
        "2024-01-15"
    );

    let datetime_frame = df! { "v" => &[" 2024-01-15 10:30:00 "] }
        .map_err(|error| error.to_string())?;
    let datetime = ToDateTimeTransformation
        .execute(&args("v", &[]))
        .map_err(|error| error.to_string())?;
    let result = datetime_frame
        .lazy()
        .select([datetime.alias("d")])
        .collect()
        .map_err(|error| error.to_string())?;
    assert!(
        result
            .column("d")
            .map_err(|error| error.to_string())?
            .get(0)
            .map_err(|error| error.to_string())?
            .to_string()
            .contains("2024-01-15 10:30:00")
    );
    Ok(())
}

#[test]
fn regex_transformations_reject_extra_params() {
    let params = HashMap::from([
        (PARAM_PATTERN.to_string(), DIGITS_PATTERN.to_string()),
        (PARAM_REPLACEMENT.to_string(), DIGITS_REPLACEMENT.to_string()),
        ("bogus".to_string(), "1".to_string()),
    ]);
    let error = RegexReplaceTransformation
        .validate_params(&params)
        .expect_err("extra parameters are rejected");
    assert!(error.to_string().contains("bogus"), "{error}");
}

#[test]
fn conversion_transformations_reject_extra_params() {
    for (name, transformation) in [
        ("ToInt", &ToIntTransformation as &dyn TransformationDefinition),
        (
            "ToBoolean",
            &ToBooleanTransformation as &dyn TransformationDefinition,
        ),
    ] {
        let params = HashMap::from([("bogus".to_string(), "1".to_string())]);
        let error = transformation
            .validate_params(&params)
            .expect_err("extra parameters are rejected");
        assert!(error.to_string().contains("bogus"), "{name}: {error}");
    }
}

#[test]
fn text_transformations_reject_extra_params() {
    for (name, transformation, params) in [
        (
            "Length",
            &LengthTransformation as &dyn TransformationDefinition,
            HashMap::from([("bogus".to_string(), "1".to_string())]),
        ),
        (
            "Contains",
            &ContainsTransformation as &dyn TransformationDefinition,
            HashMap::from([
                ("substring".to_string(), "x".to_string()),
                ("bogus".to_string(), "1".to_string()),
            ]),
        ),
    ] {
        let error = transformation
            .validate_params(&params)
            .expect_err("extra parameters are rejected");
        assert!(error.to_string().contains("bogus"), "{name}: {error}");
    }
}

#[test]
fn text_manipulation_transformations_reject_extra_params() {
    for (name, transformation, params) in [
        (
            "Concatenate",
            &ConcatenateTransformation as &dyn TransformationDefinition,
            HashMap::from([
                ("other_column".to_string(), "a".to_string()),
                ("bogus".to_string(), "1".to_string()),
            ]),
        ),
        (
            "Split",
            &SplitTransformation as &dyn TransformationDefinition,
            HashMap::from([
                ("delimiter".to_string(), ",".to_string()),
                ("bogus".to_string(), "1".to_string()),
            ]),
        ),
        (
            "Replace",
            &ReplaceTransformation as &dyn TransformationDefinition,
            HashMap::from([
                ("from".to_string(), "a".to_string()),
                ("to".to_string(), "b".to_string()),
                ("bogus".to_string(), "1".to_string()),
            ]),
        ),
        (
            "Substring",
            &SubstringTransformation as &dyn TransformationDefinition,
            HashMap::from([
                ("start".to_string(), "0".to_string()),
                ("bogus".to_string(), "1".to_string()),
            ]),
        ),
        (
            "PadLeft",
            &PadLeftTransformation as &dyn TransformationDefinition,
            HashMap::from([
                ("length".to_string(), "3".to_string()),
                ("bogus".to_string(), "1".to_string()),
            ]),
        ),
    ] {
        let error = transformation
            .validate_params(&params)
            .expect_err("extra parameters are rejected");
        assert!(error.to_string().contains("bogus"), "{name}: {error}");
    }
}

#[test]
fn concatenate_validation_accepts_its_separator() {
    ConcatenateTransformation
        .validate_params(&HashMap::from([
            ("other_column".to_string(), "last_name".to_string()),
            ("separator".to_string(), " ".to_string()),
        ]))
        .expect("the metadata-declared separator is a valid parameter");
}

#[test]
fn temporal_transformations_reject_extra_params() {
    for (name, transformation, params) in [
        (
            "ExtractYear",
            &ExtractYearTransformation as &dyn TransformationDefinition,
            HashMap::from([("bogus".to_string(), "1".to_string())]),
        ),
        (
            "AddDays",
            &AddDaysTransformation as &dyn TransformationDefinition,
            HashMap::from([
                ("days".to_string(), "1".to_string()),
                ("bogus".to_string(), "1".to_string()),
            ]),
        ),
        (
            "ToDate",
            &ToDateTransformation as &dyn TransformationDefinition,
            HashMap::from([("bogus".to_string(), "1".to_string())]),
        ),
    ] {
        let error = transformation
            .validate_params(&params)
            .expect_err("extra parameters are rejected");
        assert!(error.to_string().contains("bogus"), "{name}: {error}");
    }
}

#[test]
fn aggregate_transformations_reject_extra_params() {
    for (name, transformation, params) in [
        (
            "Sum",
            &SumTransformation as &dyn TransformationDefinition,
            HashMap::from([
                ("group_by".to_string(), "g".to_string()),
                ("alias".to_string(), "total".to_string()),
                ("bogus".to_string(), "1".to_string()),
            ]),
        ),
        (
            "Count",
            &CountTransformation as &dyn TransformationDefinition,
            HashMap::from([
                ("count_nulls".to_string(), "true".to_string()),
                ("bogus".to_string(), "1".to_string()),
            ]),
        ),
    ] {
        let error = transformation
            .validate_params(&params)
            .expect_err("extra parameters are rejected");
        assert!(error.to_string().contains("bogus"), "{name}: {error}");
    }
}

#[test]
fn expression_transformations_reject_extra_params() {
    let computed = ComputedColumnTransformation
        .validate_params(&HashMap::from([
            ("expression".to_string(), "a + 1".to_string()),
            ("output_column".to_string(), "b".to_string()),
            ("bogus".to_string(), "1".to_string()),
        ]))
        .expect_err("ComputedColumn rejects unknown parameters");
    assert!(computed.to_string().contains("bogus"), "{computed}");

    let value_map = ValueMapExprTransformation
        .validate_params(&HashMap::from([
            (
                "expression".to_string(),
                "CASE WHEN a > 0 THEN 1 ELSE 0 END".to_string(),
            ),
            ("bogus".to_string(), "1".to_string()),
        ]))
        .expect_err("ValueMapExpr rejects unknown parameters");
    assert!(value_map.to_string().contains("bogus"), "{value_map}");
}

#[test]
fn query_and_group_transformations_reject_extra_params() {
    let query = SqlQueryTransformation
        .validate_params(&HashMap::from([
            ("query".to_string(), "SELECT * FROM input".to_string()),
            ("bogus".to_string(), "1".to_string()),
        ]))
        .expect_err("SqlQuery rejects unknown parameters");
    assert!(query.to_string().contains("bogus"), "{query}");

    let aggregate = AggregateTransformation
        .validate_params(&HashMap::from([
            ("group_by".to_string(), "region".to_string()),
            (
                "aggregations".to_string(),
                r#"{"amount":"sum"}"#.to_string(),
            ),
            ("bogus".to_string(), "1".to_string()),
        ]))
        .expect_err("Aggregate rejects unknown parameters");
    assert!(aggregate.to_string().contains("bogus"), "{aggregate}");

    let group = GroupByTransformation
        .validate_params(&HashMap::from([
            ("columns".to_string(), "region".to_string()),
            (
                "aggregations".to_string(),
                r#"{"amount":"sum"}"#.to_string(),
            ),
            ("bogus".to_string(), "1".to_string()),
        ]))
        .expect_err("GroupBy rejects unknown parameters");
    assert!(group.to_string().contains("bogus"), "{group}");
}

#[test]
fn to_boolean_reads_float_zero_and_one() -> Result<(), String> {
    let frame = df! { "v" => &[1.0_f64, 0.0, 2.0] }.map_err(|error| error.to_string())?;
    let expr = ToBooleanTransformation
        .execute(&args("v", &[]))
        .map_err(|error| error.to_string())?;
    let result = frame
        .lazy()
        .select([expr.alias("b")])
        .collect()
        .map_err(|error| error.to_string())?;
    let values: Vec<Option<bool>> = result
        .column("b")
        .and_then(Column::bool)
        .map_err(|error| error.to_string())?
        .iter()
        .collect();
    assert_eq!(values, vec![Some(true), Some(false), None]);
    Ok(())
}


#[test]
fn conditional_transform_validates_inner_parameters() {
    TEST_LOOKUP.call_once(|| set_transformation_lookup(test_transformation_lookup));
    let params = HashMap::from([
        ("condition".to_string(), "x > 0".to_string()),
        ("transformation".to_string(), "Round".to_string()),
        ("transform_params".to_string(), r#"{"decimals":"bad"}"#.to_string()),
    ]);
    let error = ConditionalTransformTransformation
        .validate_params(&params)
        .expect_err("the inner Round parameters are invalid");
    assert!(error.to_string().contains("decimals"), "{error}");
}
