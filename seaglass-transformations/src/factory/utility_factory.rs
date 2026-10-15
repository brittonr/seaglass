//! Utility functions for transformation factories
//!
//! Functional core: pure helper functions for transformation factory operations.

use super::{parse_transformation_type, TransformationFactoryError};
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::{OutputMode, Transformation};

/// Utility functions for transformation factories
pub struct UtilityTransformationFactory;

impl UtilityTransformationFactory {
    /// Apply output mode to a transformation
    pub fn apply_output_mode(transformation: &mut Transformation, output_mode: OutputMode) {
        let expected_mode = output_mode.clone();
        transformation.output_mode = output_mode;
        assert_eq!(transformation.output_mode, expected_mode);
        assert!(!matches!(
            transformation.output_mode,
            OutputMode::CustomColumn(ref name) if name.is_empty()
        ));
    }

    /// Apply output mode from string parameters
    pub fn apply_output_mode_from_string(
        transformation: Transformation,
        output_mode: &str,
        custom_column: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        let mode = match output_mode {
            "newcolumn" => {
                if custom_column.is_empty() {
                    return Err(TransformationFactoryError::InvalidParameters(
                        "New column name cannot be empty".to_string(),
                    ));
                }
                OutputMode::CustomColumn(custom_column.to_string())
            }
            _ => OutputMode::Replace,
        };

        let transformed = transformation.with_output_mode(mode);
        if output_mode == "newcolumn" {
            assert!(matches!(
                transformed.output_mode,
                OutputMode::CustomColumn(ref name) if name == custom_column
            ));
            assert!(!custom_column.is_empty());
        } else {
            assert_eq!(transformed.output_mode, OutputMode::Replace);
            assert_ne!(output_mode, "newcolumn");
        }

        Ok(transformed)
    }

    /// Generate a suggested column name for a transformation.
    pub fn suggest_column_name(transformation_type: &str, source_column: &str) -> String {
        assert!(!transformation_type.trim().is_empty());
        assert!(!source_column.contains('\n'));

        let t_type = parse_transformation_type(transformation_type);
        Self::suggest_column_name_typed(t_type, source_column)
    }

    /// Generate a suggested column name using the canonical TransformationType.
    pub fn suggest_column_name_typed(
        transformation_type: TransformationType,
        source_column: &str,
    ) -> String {
        let suggested = match transformation_type {
            // Text transformations
            TransformationType::Capitalize => format!("{source_column}_title_case"),
            TransformationType::UpperCase => format!("{source_column}_uppercase"),
            TransformationType::LowerCase => format!("{source_column}_lowercase"),
            TransformationType::Trim => format!("{source_column}_clean"),
            TransformationType::Length => format!("{source_column}_char_count"),
            TransformationType::Replace => format!("{source_column}_updated"),
            TransformationType::Concatenate => format!("{source_column}_combined"),
            TransformationType::Substring => format!("{source_column}_excerpt"),
            TransformationType::Split => format!("{source_column}_split"),
            TransformationType::Contains => format!("{source_column}_has_match"),
            TransformationType::StartsWith => format!("{source_column}_starts_with"),
            TransformationType::EndsWith => format!("{source_column}_ends_with"),
            TransformationType::NormalizeWhitespace => format!("{source_column}_normalized"),
            TransformationType::RemoveNonAlphanumeric => format!("{source_column}_alphanumeric"),
            TransformationType::PadLeft => format!("{source_column}_padded_left"),
            TransformationType::PadRight => format!("{source_column}_padded_right"),

            // Numeric transformations
            TransformationType::Round => format!("{source_column}_rounded"),
            TransformationType::Abs => format!("{source_column}_absolute"),
            TransformationType::Floor => format!("{source_column}_floor"),
            TransformationType::Ceil => format!("{source_column}_ceiling"),
            TransformationType::Add => format!("{source_column}_sum"),
            TransformationType::Subtract => format!("{source_column}_difference"),
            TransformationType::Multiply => format!("{source_column}_product"),
            TransformationType::Divide => format!("{source_column}_quotient"),
            TransformationType::Mod => format!("{source_column}_remainder"),
            TransformationType::Power => format!("{source_column}_power"),
            TransformationType::Sqrt => format!("{source_column}_sqrt"),
            TransformationType::Log => format!("{source_column}_log"),

            // DateTime transformations
            TransformationType::ParseDate => format!("{source_column}_as_date"),
            TransformationType::FormatDate => format!("{source_column}_formatted"),
            TransformationType::ExtractYear => format!("{source_column}_year"),
            TransformationType::ExtractMonth => format!("{source_column}_month"),
            TransformationType::ExtractDay => format!("{source_column}_day"),
            TransformationType::ExtractHour => format!("{source_column}_hour"),
            TransformationType::ExtractMinute => format!("{source_column}_minute"),
            TransformationType::ExtractWeekday => format!("{source_column}_weekday"),
            TransformationType::ExtractQuarter => format!("{source_column}_quarter"),
            TransformationType::AddDays => format!("{source_column}_future_date"),
            TransformationType::SubtractDays => format!("{source_column}_past_date"),
            TransformationType::DateDiff => format!("{source_column}_date_diff"),

            // Regex transformations
            TransformationType::RegexExtract => format!("{source_column}_match"),
            TransformationType::RegexValidate => format!("{source_column}_is_valid"),
            TransformationType::RegexReplace => format!("{source_column}_pattern_replaced"),

            // Data operations
            TransformationType::Filter => format!("{source_column}_filtered"),
            TransformationType::Sort => format!("{source_column}_sorted"),
            TransformationType::Deduplicate => format!("{source_column}_unique"),
            TransformationType::Export => format!("{source_column}_export"),
            TransformationType::SqlQuery => format!("{source_column}_query"),
            TransformationType::Aggregate => format!("{source_column}_aggregated"),
            TransformationType::ComputedColumn => format!("{source_column}_computed"),
            TransformationType::Join => format!("{source_column}_joined"),
            TransformationType::ConditionalSplit => format!("{source_column}_split"),
            TransformationType::Sum => format!("{source_column}_sum"),
            TransformationType::Count => format!("{source_column}_count"),
            TransformationType::Average => format!("{source_column}_avg"),
            TransformationType::Min => format!("{source_column}_min"),
            TransformationType::Max => format!("{source_column}_max"),
            TransformationType::GroupBy => format!("{source_column}_grouped"),

            // Column operations
            TransformationType::RenameColumn => format!("{source_column}_renamed"),
            TransformationType::RemoveColumn => format!("{source_column}_removed"),
            TransformationType::ReorderColumns => format!("{source_column}_reordered"),
            TransformationType::FillNull => format!("{source_column}_filled"),

            // Conditional operations
            TransformationType::ConditionalReplace => format!("{source_column}_replaced"),
            TransformationType::ConditionalCast => format!("{source_column}_cast"),
            TransformationType::ConditionalNull => format!("{source_column}_nulled"),
            TransformationType::ConditionalTransform => format!("{source_column}_transformed"),
            TransformationType::ValueMap => format!("{source_column}_mapped"),
            TransformationType::ValueMapExpr => format!("{source_column}_mapped"),
            TransformationType::Mapping => format!("{source_column}_mapped"),

            // Type conversions
            TransformationType::ToString => format!("{source_column}_str"),
            TransformationType::ToInt => format!("{source_column}_int"),
            TransformationType::ToFloat => format!("{source_column}_float"),
            TransformationType::ToBoolean => format!("{source_column}_bool"),
            TransformationType::ToDate => format!("{source_column}_date"),
            TransformationType::ToDateTime => format!("{source_column}_datetime"),

            // Custom / unknown
            TransformationType::Custom(_) => format!("{source_column}_result"),
        };

        assert!(!suggested.is_empty());
        assert!(!suggested.contains('\n'));
        suggested
    }

    /// Validate a column name for use as output
    pub fn validate_column_name(column_name: &str) -> Result<(), TransformationFactoryError> {
        if column_name.trim().is_empty() {
            return Err(TransformationFactoryError::EmptyColumnName);
        }

        // Check for invalid characters (basic validation)
        if column_name.contains(|c: char| c.is_control() || c == '\n' || c == '\r' || c == '\t') {
            return Err(TransformationFactoryError::InvalidParameters(
                "Column name contains invalid characters".to_string(),
            ));
        }

        assert!(!column_name.trim().is_empty());
        assert!(!column_name.contains(|c: char| c.is_control()));
        Ok(())
    }

    /// Generate a safe column name by removing/replacing invalid characters
    pub fn sanitize_column_name(column_name: &str) -> String {
        let sanitized = column_name
            .trim()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>()
            .trim_matches('_')
            .to_string();

        assert!(!sanitized.contains(|c: char| c.is_control()));
        assert_eq!(sanitized, sanitized.trim_matches('_'));
        sanitized
    }

    /// Get transformation category for UI grouping.
    pub fn get_transformation_category(transformation_type: &str) -> &'static str {
        assert!(!transformation_type.trim().is_empty());

        let t_type = parse_transformation_type(transformation_type);
        let category = if t_type.is_data_operation() {
            "Data Operations"
        } else if matches!(
            t_type,
            TransformationType::RegexExtract
                | TransformationType::RegexValidate
                | TransformationType::RegexReplace
        ) {
            "Pattern Matching"
        } else if matches!(
            t_type,
            TransformationType::Round
                | TransformationType::Ceil
                | TransformationType::Floor
                | TransformationType::Abs
                | TransformationType::Add
                | TransformationType::Subtract
                | TransformationType::Multiply
                | TransformationType::Divide
                | TransformationType::Mod
                | TransformationType::Power
                | TransformationType::Sqrt
                | TransformationType::Log
        ) {
            "Numeric"
        } else if matches!(
            t_type,
            TransformationType::FormatDate
                | TransformationType::ParseDate
                | TransformationType::DateDiff
                | TransformationType::AddDays
                | TransformationType::SubtractDays
                | TransformationType::ExtractYear
                | TransformationType::ExtractMonth
                | TransformationType::ExtractDay
                | TransformationType::ExtractHour
                | TransformationType::ExtractMinute
                | TransformationType::ExtractQuarter
                | TransformationType::ExtractWeekday
                | TransformationType::ToDate
                | TransformationType::ToDateTime
        ) {
            "Date & Time"
        } else if matches!(
            t_type,
            TransformationType::ToString
                | TransformationType::ToInt
                | TransformationType::ToFloat
                | TransformationType::ToBoolean
        ) {
            "Type Conversion"
        } else if matches!(t_type, TransformationType::Custom(_)) {
            "Other"
        } else {
            "Text & String"
        };

        assert!(!category.is_empty());
        assert!(!category.contains('\n'));
        category
    }

    /// Check if a transformation requires parameters.
    pub fn requires_parameters(transformation_type: &str) -> bool {
        assert!(!transformation_type.trim().is_empty());

        let t_type = parse_transformation_type(transformation_type);
        // Parameterless transforms
        !matches!(
            t_type,
            TransformationType::Capitalize
                | TransformationType::UpperCase
                | TransformationType::LowerCase
                | TransformationType::Trim
                | TransformationType::Length
                | TransformationType::Abs
                | TransformationType::Floor
                | TransformationType::Ceil
                | TransformationType::Sqrt
                | TransformationType::ExtractYear
                | TransformationType::ExtractMonth
                | TransformationType::ExtractDay
                | TransformationType::ExtractHour
                | TransformationType::ExtractMinute
                | TransformationType::ExtractQuarter
                | TransformationType::ExtractWeekday
                | TransformationType::NormalizeWhitespace
                | TransformationType::RemoveNonAlphanumeric
                | TransformationType::ToInt
                | TransformationType::ToFloat
                | TransformationType::ToString
        )
    }
}
