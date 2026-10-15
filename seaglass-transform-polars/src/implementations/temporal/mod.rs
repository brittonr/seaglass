//! Functional core: datetime transformation implementations
//!
//! This module provides all datetime transformations organized into focused sub-modules.
//! The transformations are grouped by functionality:
//! - Parsing operations: ParseDate, FormatDate
//! - Extraction operations: ExtractYear, ExtractMonth, ExtractDay, ExtractHour, ExtractMinute, ExtractWeekday, ExtractQuarter
//! - Arithmetic operations: AddDays, SubtractDays, DateDiff
//! - Conversion operations: ToDate

pub mod arithmetic;
pub mod common;
pub mod conversion;
pub mod extraction;
pub mod parsing;

// Re-export all transformations for convenience
pub use parsing::{FormatDateTransformation, ParseDateTransformation};

pub use extraction::{
    ExtractDayTransformation, ExtractHourTransformation, ExtractMinuteTransformation,
    ExtractMonthTransformation, ExtractQuarterTransformation, ExtractWeekdayTransformation,
    ExtractYearTransformation,
};

pub use arithmetic::{AddDaysTransformation, DateDiffTransformation, SubtractDaysTransformation};

pub use conversion::{ToDateTimeTransformation, ToDateTransformation};

/// Build all Polars-backed datetime transformations in deterministic registration order.
pub fn datetime_transformations() -> Vec<(&'static str, crate::registry::BoxedTransformation)> {
    vec![
        ("ParseDate", Box::new(ParseDateTransformation)),
        ("FormatDate", Box::new(FormatDateTransformation)),
        ("ExtractYear", Box::new(ExtractYearTransformation)),
        ("ExtractMonth", Box::new(ExtractMonthTransformation)),
        ("ExtractDay", Box::new(ExtractDayTransformation)),
        ("ExtractHour", Box::new(ExtractHourTransformation)),
        ("ExtractMinute", Box::new(ExtractMinuteTransformation)),
        ("ExtractWeekday", Box::new(ExtractWeekdayTransformation)),
        ("ExtractQuarter", Box::new(ExtractQuarterTransformation)),
        ("AddDays", Box::new(AddDaysTransformation)),
        ("SubtractDays", Box::new(SubtractDaysTransformation)),
        ("DateDiff", Box::new(DateDiffTransformation)),
        ("ToDate", Box::new(ToDateTransformation)),
        ("ToDateTime", Box::new(ToDateTimeTransformation)),
    ]
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datetime_registry_includes_type_conversions() {
        let names: Vec<&str> = datetime_transformations()
            .into_iter()
            .map(|(name, _)| name)
            .collect();

        assert!(names.contains(&"ToDate"));
        assert!(names.contains(&"ToDateTime"));
    }
}
