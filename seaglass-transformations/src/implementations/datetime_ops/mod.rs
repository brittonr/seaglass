//! Compatibility facade for Polars-backed datetime transformations.

pub mod arithmetic;
pub mod common;
pub mod conversion;
pub mod extraction;
pub mod parsing;

pub use seaglass_transform_polars::implementations::datetime_ops::{
    AddDaysTransformation, DateDiffTransformation, ExtractDayTransformation,
    ExtractHourTransformation, ExtractMinuteTransformation, ExtractMonthTransformation,
    ExtractQuarterTransformation, ExtractWeekdayTransformation, ExtractYearTransformation,
    FormatDateTransformation, ParseDateTransformation, SubtractDaysTransformation,
    ToDateTimeTransformation, ToDateTransformation,
};

/// Register all datetime transformations.
pub fn register_datetime_transformations() -> Result<(), crate::registry::RegistryError> {
    use crate::registry::register_transformation;

    for (name, transformation) in
        seaglass_transform_polars::implementations::datetime_ops::datetime_transformations()
    {
        register_transformation(name, transformation)?;
    }

    Ok(())
}
