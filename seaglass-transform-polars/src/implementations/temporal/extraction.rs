//! Functional core: date/time component extraction transformations
//!
//! This module provides transformations for extracting specific components from dates:
//! - ExtractYear: Extract year from date
//! - ExtractMonth: Extract month from date
//! - ExtractDay: Extract day from date
//! - ExtractHour: Extract hour from datetime
//! - ExtractMinute: Extract minute from datetime
//! - ExtractWeekday: Extract weekday from date
//! - ExtractQuarter: Extract quarter from date

use super::common::*;
use crate::registry::*;

/// ExtractYear transformation - extract year from date
pub struct ExtractYearTransformation;

impl TransformationDefinition for ExtractYearTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ExtractYear".to_string(),
            category: TransformationCategory::DateTime,
            description: "Extract year from date column".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![Example {
                input: "2023-12-25".to_string(),
                params: std::collections::HashMap::new(),
                output: "2023".to_string(),
                description: Some("Extract year component".to_string()),
            }],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::Date)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        Ok(temporal_operand(&args.column, "ExtractYear").dt().year())
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

/// ExtractMonth transformation - extract month from date
pub struct ExtractMonthTransformation;

impl TransformationDefinition for ExtractMonthTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ExtractMonth".to_string(),
            category: TransformationCategory::DateTime,
            description: "Extract month from date column".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![Example {
                input: "2023-12-25".to_string(),
                params: std::collections::HashMap::new(),
                output: "12".to_string(),
                description: Some("Extract month component".to_string()),
            }],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::Date)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        Ok(temporal_operand(&args.column, "ExtractMonth").dt().month())
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

/// ExtractDay transformation - extract day from date
pub struct ExtractDayTransformation;

impl TransformationDefinition for ExtractDayTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ExtractDay".to_string(),
            category: TransformationCategory::DateTime,
            description: "Extract day from date column".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![Example {
                input: "2023-12-25".to_string(),
                params: std::collections::HashMap::new(),
                output: "25".to_string(),
                description: Some("Extract day component".to_string()),
            }],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::Date)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        Ok(temporal_operand(&args.column, "ExtractDay").dt().day())
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

/// ExtractHour transformation - extract hour from datetime
pub struct ExtractHourTransformation;

impl TransformationDefinition for ExtractHourTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ExtractHour".to_string(),
            category: TransformationCategory::DateTime,
            description: "Extract hour from datetime column".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![Example {
                input: "2023-12-25 14:30:00".to_string(),
                params: std::collections::HashMap::new(),
                output: "14".to_string(),
                description: Some("Extract hour component".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: default_performance_hints(),
            memory_hints: default_memory_hints(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        Ok(datetime_operand(&args.column, "ExtractHour").dt().hour())
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

/// ExtractMinute transformation - extract minute from datetime
pub struct ExtractMinuteTransformation;

impl TransformationDefinition for ExtractMinuteTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ExtractMinute".to_string(),
            category: TransformationCategory::DateTime,
            description: "Extract minute from datetime column".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![Example {
                input: "2023-12-25 14:30:00".to_string(),
                params: std::collections::HashMap::new(),
                output: "30".to_string(),
                description: Some("Extract minute component".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: default_performance_hints(),
            memory_hints: default_memory_hints(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        Ok(datetime_operand(&args.column, "ExtractMinute").dt().minute())
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

/// ExtractWeekday transformation - extract weekday from date
pub struct ExtractWeekdayTransformation;

impl TransformationDefinition for ExtractWeekdayTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ExtractWeekday".to_string(),
            category: TransformationCategory::DateTime,
            description: "Extract weekday from date column (1=Monday, 7=Sunday)".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![Example {
                input: "2023-12-25".to_string(),
                params: std::collections::HashMap::new(),
                output: "1".to_string(),
                description: Some("Extract weekday (Monday=1)".to_string()),
            }],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::Date)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        Ok(temporal_operand(&args.column, "ExtractWeekday").dt().weekday())
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

/// ExtractQuarter transformation - extract quarter from date
pub struct ExtractQuarterTransformation;

impl TransformationDefinition for ExtractQuarterTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ExtractQuarter".to_string(),
            category: TransformationCategory::DateTime,
            description: "Extract quarter from date column (1-4)".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![Example {
                input: "2023-12-25".to_string(),
                params: std::collections::HashMap::new(),
                output: "4".to_string(),
                description: Some("Extract quarter (Q4)".to_string()),
            }],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::Date)],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        Ok(temporal_operand(&args.column, "ExtractQuarter").dt().quarter())
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}
